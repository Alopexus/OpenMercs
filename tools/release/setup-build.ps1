# -Verifier is the packed runtime's mercs-update.exe, final: signed by the
# publisher, if it ever is, before the packs and this setup are made.
param([Parameter(Mandatory)][string]$Out,[Parameter(Mandatory)][string]$Verifier,[string]$Source,
    [switch]$TestPolicy,[switch]$Distribution,[switch]$FixtureVerifier)
$ErrorActionPreference='Stop'
if(!$Source){$Source=Join-Path $PSScriptRoot '../..'}
$compiler=Join-Path $env:SystemRoot 'Microsoft.NET/Framework64/v4.0.30319/csc.exe'
if(Test-Path -LiteralPath $Out){throw 'Choose a new setup executable path'}
# Fixture and ordinary local builds default to the isolated review identity.
$defines=if($Distribution){'/define:DISTRIBUTION'}else{'/define:REVIEW'}
$file=(Get-Item -LiteralPath (Join-Path $PSScriptRoot 'Setup.cs')).FullName
$scene=(Get-Item -LiteralPath (Join-Path $Source 'assets/Menu_Background.png')).FullName
$logo=(Get-Item -LiteralPath (Join-Path $Source 'assets/OpenMercs_Wordmark_1200.png')).FullName
$Out=[IO.Path]::GetFullPath($Out)
$fonts=Join-Path $Source 'crates/mercs-client/fonts'
$resources=@("/resource:$scene,scene","/resource:$logo,wordmark","/resource:$PSScriptRoot/NOTICE.txt,notice",
    "/resource:$fonts/BarlowCondensed-Bold.ttf,bold","/resource:$fonts/BarlowCondensed-SemiBold.ttf,semibold",
    "/resource:$fonts/Barlow-Regular.ttf,regular","/resource:$fonts/IBMPlexMono-Regular.ttf,mono")
# The setup carries the verifier, so that it alone is enough to download and
# install a release. A review setup must never look at the public feed, and a
# public one must: the channel is compiled into the verifier.
$Verifier=(Get-Item -LiteralPath $Verifier).FullName
$channel=(& $Verifier --release-info | ConvertFrom-Json).channel
if($LASTEXITCODE -or !$channel){throw 'The verifier does not answer'}
if(!$FixtureVerifier -and $Distribution -eq ($channel -ceq 'local')){throw "A verifier of the $channel channel does not belong in this setup"}
$resources+="/resource:$Verifier,verifier"
# Use the approved game artwork as a single PNG entry in the PE icon group.
$png=[IO.File]::ReadAllBytes((Join-Path $Source 'assets/OpenMercs_Icon_64.png'))
$icon=Join-Path ([IO.Path]::GetDirectoryName($Out)) ([Guid]::NewGuid().ToString('N')+'.ico')
$writer=New-Object IO.BinaryWriter([IO.File]::Open($icon,[IO.FileMode]::CreateNew))
try{
    $writer.Write([byte[]](0,0,1,0,1,0,64,64,0,0,1,0,32,0))
    $writer.Write([int]$png.Length)
    $writer.Write([int]22)
    $writer.Write($png)
}finally{$writer.Dispose()}
try{
    & $compiler $defines /nologo /target:winexe /platform:x64 /optimize+ /codepage:65001 /r:System.Windows.Forms.dll /r:System.Drawing.dll /r:Microsoft.CSharp.dll "/out:$Out" "/win32icon:$icon" @resources $file
    if($LASTEXITCODE){throw "setup build failed $LASTEXITCODE"}
}finally{Remove-Item -LiteralPath $icon}
Get-FileHash -LiteralPath $Out
$built=[Reflection.Assembly]::Load([IO.File]::ReadAllBytes($Out))
$inside=$built.GetManifestResourceStream('verifier')
$carried=[BitConverter]::ToString([Security.Cryptography.SHA256]::Create().ComputeHash($inside)).Replace('-','')
if($carried -cne (Get-FileHash -LiteralPath $Verifier).Hash){throw 'The setup does not carry the verifier it was given'}
"carries the $channel verifier $carried"

# Headless policy checks use synthetic files only. Never construct the form,
# invoke the helper, open the registry or resolve Windows shortcut folders.
if($TestPolicy){
    $type=$built.GetType('Setup',$true)
    $registration=if($Distribution){'OpenMercs'}else{'OpenMercsReview'}
    $product=if($Distribution){'OpenMercs'}else{'OpenMercs Review'}
    foreach($field in @{Registration=$registration;Product=$product}.GetEnumerator()){
        $actual=$type.GetField($field.Key,[Reflection.BindingFlags]'Static,NonPublic').GetRawConstantValue()
        if($actual -cne $field.Value){throw 'Setup identity mismatch'}
    }
    $check=$type.GetMethod('CheckDestination',[Reflection.BindingFlags]'Static,NonPublic')
    $dir=Join-Path ([IO.Path]::GetDirectoryName($Out)) ([Guid]::NewGuid().ToString('N'))
    function Assert-SetupDestination([string]$Expected){
        try{$actual=if($check.Invoke($null,@([string]$dir))){'resume'}else{'install'}}
        catch{
            if($_.Exception.GetBaseException() -isnot [IO.IOException]){throw}
            $actual='reject'
        }
        if($Expected -ne $actual){throw "Expected $Expected, got $actual"}
    }
    Assert-SetupDestination install
    [void][IO.Directory]::CreateDirectory($dir)
    Assert-SetupDestination reject
    $marker=Join-Path $dir '.openmercs-removed'
    [IO.File]::WriteAllText($marker,"OpenMercs review 1`n")
    Assert-SetupDestination reject
    [IO.File]::WriteAllText($marker,'OpenMercs review 1')
    Assert-SetupDestination install
    foreach($name in 'mercs-update.exe','OpenMercs-Setup.exe','writer.lock'){
        [IO.File]::WriteAllText((Join-Path $dir $name),'')
    }
    Assert-SetupDestination install
    # A directory where removal leaves a file is not the removed state.
    $leftSetup=Join-Path $dir 'OpenMercs-Setup.exe'
    [IO.File]::Delete($leftSetup);[void][IO.Directory]::CreateDirectory($leftSetup)
    Assert-SetupDestination reject
    [IO.Directory]::Delete($leftSetup);[IO.File]::WriteAllText($leftSetup,'')
    Assert-SetupDestination install
    [IO.File]::WriteAllText((Join-Path $dir 'career.sav'),'keep')
    Assert-SetupDestination reject
    [IO.File]::WriteAllText((Join-Path $dir 'current.json'),'{}')
    Assert-SetupDestination resume
    if([IO.File]::ReadAllText((Join-Path $dir 'career.sav')) -ne 'keep'){throw 'User file changed'}
    "10 destination checks passed in $dir"
    # What is beside the setup says where the release comes from.
    $alone=$type.GetMethod('Alone',[Reflection.BindingFlags]'Static,NonPublic')
    function Assert-Alone([bool]$Expected,[string]$Folder){
        if($alone.Invoke($null,@([string]$Folder)) -ne $Expected){throw "Expected alone=$Expected in $Folder"}
    }
    # The files beside a setup: none, some, all of them, one cut and one
    # changed. Two packs of a made-up release.
    $missing=$type.GetMethod('Missing',[Reflection.BindingFlags]'Static,NonPublic')
    $damaged=$type.GetMethod('Damaged',[Reflection.BindingFlags]'Static,NonPublic')
    $beside=[IO.Directory]::CreateDirectory("$dir-package").FullName
    function Assert-SetupFiles($Method,[string[]]$Says,[string[]]$Not){
        $said=[string]$Method.Invoke($null,@([string]$beside))
        if(!$Says -and $said){throw "Expected nothing, got: $said"}
        foreach($word in $Says){if(!$said.Contains($word)){throw "Expected '$word', got: $said"}}
        foreach($word in $Not){if($said.Contains($word)){throw "Unexpected '$word' in: $said"}}
    }
    $page='https://github.com/Alopexus/OpenMercs/releases'
    [IO.File]::WriteAllText("$beside/mercs-update.exe",'the separate verifier')
    Assert-Alone $true $beside
    Assert-SetupFiles $missing @('windows-x64.json','windows-x64.sig','every file named windows-x64-','same folder as this setup',$page,$beside)
    $one='windows-x64-0000.pack';$two='windows-x64-0001.pack'
    $rows=foreach($pack in @($one,'first'),@($two,'second')){
        $bytes=[Text.Encoding]::ASCII.GetBytes($pack[1])
        $sum=[BitConverter]::ToString([Security.Cryptography.SHA256]::Create().ComputeHash($bytes)).Replace('-','').ToLowerInvariant()
        '{"name":"'+$pack[0]+'","sha256":"'+$sum+'","size":'+$bytes.Length+'}'
    }
    [IO.File]::WriteAllText("$beside/windows-x64.json",'{"files":[{"path":"a","sha256":"0","size":1}],"parts":['+($rows -join ',')+'],"schema":1}')
    [IO.File]::WriteAllText("$beside/windows-x64.sig",'signature')
    Assert-Alone $false $beside
    Assert-SetupFiles $missing @($one,$two,$page) @('NOT COMPLETE','windows-x64.sig','every file')
    [IO.File]::WriteAllText("$beside/$one",'first')
    Assert-SetupFiles $missing @($two) @($one)
    [IO.File]::WriteAllText("$beside/$two",'sec')
    Assert-SetupFiles $missing @('NOT COMPLETE',$two) @($one,'MISSING')
    [IO.File]::WriteAllText("$beside/$two",'sEcond')
    Assert-SetupFiles $missing
    Assert-SetupFiles $damaged @('DAMAGED',$two,$page,'Nothing was installed') @($one)
    [IO.File]::WriteAllText("$beside/$two",'second')
    Assert-SetupFiles $missing
    Assert-SetupFiles $damaged
    [IO.File]::WriteAllText("$beside/windows-x64.json",'half a li')
    Assert-SetupFiles $missing @('cannot be read','every file named')
    "11 package checks passed in $beside"
}
