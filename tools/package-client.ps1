#requires -Version 5.1
# B15 (the owner's Q18 of stage 10, ADR 0083's amendment): copy a built
# mercs-client.exe and every folder it reads at run time into one new folder,
# so the copy runs with no source tree and no launcher. Each folder lands
# under the name the client looks for beside its executable
# (crates/mercs-client/src/bundled.rs):
#
#   <exe>                         the client, as -Name
#   mercs-smacker.exe             ADR 0026's media helper (the one the exe was built with)
#   remake/                       assets/remake: the remade Mechs (B14), and the city's
#                                 roof tiers, street props and roof props (city-tiers,
#                                 city-props, city-roofs: ADR 0108 and 0173)
#   shell-environments/<room>/runtime/
#                                 assets/shell-environments: each room's exact package
#   shell-music/                  assets/shell-music (ADR 0030)
#   soundtrack/                   assets/soundtrack: the remade mission music
#   sounds/                       assets/sounds: the owner's thunder and tree fall
#   texture-cache-bc7/            -ShippedTextures: the shipped BC7 maps (ADR 0047), optional
#   world-packages/NN-<name>/     -WorldRoots, in order: the remade world (ADR 0049), optional
#   licences/                     libsmacker (LGPL, with its source and the helper's) and libopus
#   package.json                  what was copied, from where, and its size
#
# and beside the package, not in it (-Symbols, <Output's parent>\symbols):
#
#   <commit>\mercs_client.pdb     the exe's own PDB, matched by the GUID in its debug record
#   <commit>\symbols.json         the commit, the exe's sha256, the GUID and where it came from
#
# The original's files are never copied: the player's install (MERCS_PRJ)
# stays where it is. Check the result with tools/check-client-package.ps1.
#
#   powershell -NoProfile -File tools/package-client.ps1 -Output <package folder> `
#       -Target <cargo target folder> -Exe <target>\release\mercs-client.exe `
#       -ShippedTextures '<imports>\remake\world\<bake>' `
#       -WorldRoots '<imports>\...\packages;<imports>\...\packages'
#
# From Git Bash name a network share by a drive letter (MSYS rewrites a \\server argument)
# and separate world roots with ';' (-File passes a list as one string).
[CmdletBinding()]
param(
    # A NEW folder (or an empty one) to package into.
    [Parameter(Mandatory=$true)][string]$Output,
    # The Cargo target directory the exe was built in; <tree>/target when empty.
    [string]$Target = '',
    # The exe to package; <Target>/release/mercs-client.exe when empty (a
    # renamed copy such as wave5-stage12b.exe packages the same way).
    [string]$Exe = '',
    # Its name in the package; a name starting mercs-client keeps it visible
    # to the swarm's GPU waiters.
    [ValidatePattern('^[A-Za-z0-9_.-]+\.exe$')][string]$Name = 'mercs-client.exe',
    # The tree whose assets are copied; this script's tree when empty. Use
    # the tree the exe was built from.
    [string]$Source = '',
    # The shipped textures' folder (a bc7-bake), copied as texture-cache-bc7:
    # its .bc7z/.bc7 maps and traced.json (manifest/ is not read by the client).
    [string]$ShippedTextures = '',
    # Remade world package roots, in MERCS_WORLD_ASSETS_DIR's order, copied as
    # world-packages/01-<name>, 02-<name>, ... (the client reads them in that
    # order; the world is drawn remade only under MERCS_WORLD_ASSETS=remade).
    [string[]]$WorldRoots = @(),
    # Where the exe's PDB is kept, beside the package and never in it:
    # <Symbols>\<commit>\mercs_client.pdb with symbols.json. <Output's
    # parent>\symbols when empty.
    [string]$Symbols = '',
    # Package without keeping the PDB (an exe whose PDB is gone).
    [switch]$NoSymbols
)
$ErrorActionPreference = 'Stop'
# `powershell -File` hands a list over as one string: take `;` between roots,
# as MERCS_WORLD_ASSETS_DIR does.
$WorldRoots = @($WorldRoots | ForEach-Object { $_ -split ';' } | ForEach-Object { $_.Trim() } | Where-Object { $_ })

function Absolute([string]$path) { [IO.Path]::GetFullPath($path) }
function U32([byte[]]$bytes, [int64]$at) { [BitConverter]::ToUInt32($bytes, [int]$at) }
# The exe's CodeView record (RSDS): the GUID and age the linker gave its PDB,
# and the PDB's path as linked. Bytes are read as Latin-1, one char a byte.
function ExeDebugId([string]$path) {
    $latin = [Text.Encoding]::GetEncoding(28591)
    $m = [regex]::Match($latin.GetString([IO.File]::ReadAllBytes($path)), 'RSDS([\s\S]{16})([\s\S]{4})([ -~]+?\.pdb)\x00')
    if (!$m.Success) { return $null }
    [ordered]@{
        guid = (New-Object Guid (,[byte[]]$latin.GetBytes($m.Groups[1].Value))).ToString()
        age = [BitConverter]::ToUInt32($latin.GetBytes($m.Groups[2].Value), 0)
        pdb = $m.Groups[3].Value
    }
}
# A PDB's GUID and age, from its info stream (stream 1 of the MSF 7.00
# container): the superblock names the directory's block map, the directory
# lists each stream's size and blocks, and stream 1 opens with the version,
# the signature, the age and the GUID.
function PdbDebugId([string]$path) {
    $b = [IO.File]::ReadAllBytes($path)
    if ($b.Length -lt 56 -or [Text.Encoding]::ASCII.GetString($b, 0, 24) -ne 'Microsoft C/C++ MSF 7.00') { return $null }
    $block = [int64](U32 $b 32); $dirBytes = [int64](U32 $b 44); $mapAt = [int64](U32 $b 52)
    $dirBlocks = [int64][math]::Ceiling($dirBytes / $block)
    $dir = New-Object byte[] ($dirBlocks * $block)
    for ($i = 0; $i -lt $dirBlocks; $i++) {
        [Array]::Copy($b, [int64](U32 $b ($mapAt * $block + 4 * $i)) * $block, $dir, $i * $block, $block)
    }
    $streams = [int64](U32 $dir 0)
    if ($streams -lt 2) { return $null }
    $size0 = U32 $dir 4
    $blocks0 = if ($size0 -eq [uint32]::MaxValue) { 0 } else { [int64][math]::Ceiling($size0 / $block) }
    $info = [int64](U32 $dir (4 + 4 * $streams + 4 * $blocks0)) * $block
    [ordered]@{
        guid = (New-Object Guid (,[byte[]]$b[($info + 12)..($info + 27)])).ToString()
        age = U32 $b ($info + 8)
    }
}
function FolderBytes([string]$path) {
    $files = @(Get-ChildItem -LiteralPath $path -Recurse -File -Force)
    [ordered]@{ files = $files.Count; bytes = [int64](($files | Measure-Object -Property Length -Sum).Sum) }
}

$tree = if ($Source) { Absolute $Source } else { Absolute (Join-Path $PSScriptRoot '..') }
if (!(Test-Path -LiteralPath (Join-Path $tree 'crates/mercs-client') -PathType Container)) { throw "Not an OpenMercs tree: $tree" }
if (!$Target) { $Target = Join-Path $tree 'target' }
$Target = Absolute $Target
if (!$Exe) { $Exe = Join-Path $Target 'release/mercs-client.exe' }
$Exe = Absolute $Exe
if (!(Test-Path -LiteralPath $Exe -PathType Leaf)) { throw "No exe at $Exe" }
$Output = Absolute $Output
if ((Test-Path -LiteralPath $Output) -and @(Get-ChildItem -LiteralPath $Output -Force).Count) { throw "Choose a NEW or empty output folder: $Output" }
New-Item -ItemType Directory -Force -Path $Output | Out-Null

# The media helper the exe was built with: build.rs bakes its path into the
# exe (MERCS_BUILT_SMACKER); the newest one in the target dir otherwise.
$text = [Text.Encoding]::ASCII.GetString([IO.File]::ReadAllBytes($Exe))
$baked = [regex]::Matches($text, '[A-Za-z]:[\\/][ -~]{1,400}?mercs-smacker\.exe') | ForEach-Object { $_.Value } | Where-Object { Test-Path -LiteralPath $_ -PathType Leaf } | Select-Object -First 1
$helper = if ($baked) { $baked } else {
    Get-ChildItem -Path (Join-Path $Target 'release/build') -Filter 'mercs-smacker.exe' -Recurse -File -ErrorAction SilentlyContinue | Sort-Object LastWriteTime -Descending | Select-Object -First 1 -ExpandProperty FullName
}
if (!$helper) { throw "No mercs-smacker.exe for $Exe (neither its baked path nor $Target\release\build\mercs-client-*\out)" }

$manifest = [ordered]@{
    made = (Get-Date).ToString('s'); tree = $tree
    commit = $(try { (& git -C $tree rev-parse HEAD 2>$null) } catch { $null })
    exe = [ordered]@{ from = $Exe; name = $Name; sha256 = (Get-FileHash -LiteralPath $Exe -Algorithm SHA256).Hash.ToLowerInvariant() }
    helper = [ordered]@{ from = $helper; how = $(if ($baked) { 'the path baked into the exe' } else { 'the newest in the target dir' }) }
    folders = [ordered]@{}
}
Copy-Item -LiteralPath $Exe -Destination (Join-Path $Output $Name)
Copy-Item -LiteralPath $helper -Destination (Join-Path $Output 'mercs-smacker.exe')

# The exe's symbols (the owner, checklist 18, 2026-11-13: "Yes"): its PDB is
# kept beside the package, not in it, under the build's commit, so the
# mercs-client.exe+0x... frames of a tester's crash report (ADR 0195) can be
# named here. The PDB is the one whose GUID the exe's debug record names:
# the linked path first, then <Target>\release; a PDB a later build
# overwrote does not match and is not kept.
if (!$NoSymbols) {
    $id = ExeDebugId $Exe
    if (!$id) { throw "No debug record (RSDS) in $Exe; package with -NoSymbols to go without its PDB" }
    $pdb = @($id.pdb, (Join-Path $Target 'release/mercs_client.pdb')) |
        Where-Object { $_ -and (Test-Path -LiteralPath $_ -PathType Leaf) } |
        Where-Object { $p = PdbDebugId $_; $p -and $p.guid -eq $id.guid } |
        Select-Object -First 1
    if (!$pdb) { throw "No PDB matching $Exe (GUID $($id.guid); linked as $($id.pdb)); package with -NoSymbols to go without it" }
    $Symbols = if ($Symbols) { Absolute $Symbols } else { Join-Path (Split-Path -Parent $Output) 'symbols' }
    $short = if ($manifest.commit) { $manifest.commit.Substring(0, 8) } else { 'no-commit' }
    $keep = Join-Path $Symbols $short
    $kept = Join-Path $keep 'mercs_client.pdb'
    # A second build of one commit (another exe) keeps its own beside it.
    if ((Test-Path -LiteralPath $kept) -and (PdbDebugId $kept).guid -ne $id.guid) {
        $keep = Join-Path $Symbols ('{0}-{1}' -f $short, $id.guid.Substring(0, 8))
        $kept = Join-Path $keep 'mercs_client.pdb'
    }
    New-Item -ItemType Directory -Force -Path $keep | Out-Null
    Copy-Item -LiteralPath $pdb -Destination $kept -Force
    $symbolsJson = [ordered]@{
        commit = $manifest.commit; exe = $manifest.exe.sha256; exe_name = $Name
        guid = $id.guid; age = $id.age; linked_as = $id.pdb; from = $pdb
        sha256 = (Get-FileHash -LiteralPath $kept -Algorithm SHA256).Hash.ToLowerInvariant()
    }
    [IO.File]::WriteAllText((Join-Path $keep 'symbols.json'), ($symbolsJson | ConvertTo-Json -Depth 3))
    $manifest.symbols = [ordered]@{ kept = $kept; guid = $id.guid; age = $id.age }
}

# The project's own folders, beside the exe under the names bundled.rs looks for.
foreach ($pair in @(@('remake','assets/remake'), @('shell-music','assets/shell-music'), @('soundtrack','assets/soundtrack'), @('sounds','assets/sounds'))) {
    $from = Join-Path $tree $pair[1]
    if (!(Test-Path -LiteralPath $from -PathType Container)) { throw "Missing $from" }
    Copy-Item -LiteralPath $from -Destination (Join-Path $Output $pair[0]) -Recurse
    $manifest.folders[$pair[0]] = [ordered]@{ from = $from } + (FolderBytes (Join-Path $Output $pair[0]))
}
# The shell's rooms: each room's runtime folder, the exact authored package
# shell_environment.rs loads (scene.json and its files), nothing of the
# Blender sources or exports beside it.
$rooms = Join-Path $tree 'assets/shell-environments'
$roomNames = @(Get-ChildItem -LiteralPath $rooms -Directory | Where-Object { Test-Path -LiteralPath (Join-Path $_.FullName 'runtime/scene.json') -PathType Leaf } | ForEach-Object { $_.Name })
if ($roomNames.Count -lt 4) { throw "Expected the four rooms in $rooms, found: $($roomNames -join ', ')" }
foreach ($room in $roomNames) {
    $to = Join-Path $Output "shell-environments/$room"
    New-Item -ItemType Directory -Force -Path $to | Out-Null
    Copy-Item -LiteralPath (Join-Path $rooms "$room/runtime") -Destination $to -Recurse
}
$manifest.folders['shell-environments'] = [ordered]@{ from = $rooms; rooms = $roomNames } + (FolderBytes (Join-Path $Output 'shell-environments'))

if ($ShippedTextures) {
    $from = Absolute $ShippedTextures
    if (!(Test-Path -LiteralPath (Join-Path $from 'traced.json') -PathType Leaf)) { throw "Not a shipped textures folder (no traced.json): $from" }
    $to = Join-Path $Output 'texture-cache-bc7'
    New-Item -ItemType Directory -Force -Path $to | Out-Null
    Get-ChildItem -LiteralPath $from -File | Where-Object { $_.Extension -in @('.bc7z','.bc7') -or $_.Name -eq 'traced.json' } | Copy-Item -Destination $to
    $manifest.folders['texture-cache-bc7'] = [ordered]@{ from = $from } + (FolderBytes $to)
}
if ($WorldRoots.Count) {
    $i = 0
    $roots = @()
    foreach ($root in $WorldRoots) {
        $i++
        $from = Absolute $root
        if (!(Test-Path -LiteralPath $from -PathType Container)) { throw "No world package root at $from" }
        # Named by the folder above `packages` (the run's name), numbered so
        # the client reads them in the order given.
        $leaf = Split-Path -Leaf $from
        if ($leaf -eq 'packages') { $leaf = Split-Path -Leaf (Split-Path -Parent $from) }
        $leaf = ($leaf -replace '[^A-Za-z0-9_.-]', '-')
        $to = Join-Path $Output ('world-packages/{0:D2}-{1}' -f $i, $leaf)
        New-Item -ItemType Directory -Force -Path (Split-Path -Parent $to) | Out-Null
        Copy-Item -LiteralPath $from -Destination $to -Recurse
        $roots += [ordered]@{ from = $from; to = (Split-Path -Leaf $to) }
    }
    $manifest.folders['world-packages'] = [ordered]@{ roots = $roots } + (FolderBytes (Join-Path $Output 'world-packages'))
}

# Licences: libsmacker is LGPL and its helper is a separate program so it can
# be replaced (ADR 0026): its source and the helper's travel with it, as
# tools/smacker/package-native.ps1 packages them. libopus is BSD-3, linked.
$licences = Join-Path $Output 'licences'
New-Item -ItemType Directory -Force -Path "$licences/libsmacker-source" | Out-Null
Copy-Item -LiteralPath (Join-Path $tree 'COPYING') -Destination "$licences/COPYING"
Copy-Item -LiteralPath (Join-Path $tree 'tools/release/NOTICE.txt') -Destination "$licences/NOTICE.txt"
foreach ($file in @('smacker.c','smacker.h','smk_bitstream.c','smk_bitstream.h','smk_hufftree.c','smk_hufftree.h','smk_malloc.h','COPYING','README','UPSTREAM.md','PATCHES.md')) {
    Copy-Item -LiteralPath (Join-Path $tree "third_party/libsmacker/$file") -Destination "$licences/libsmacker-source/$file"
}
Copy-Item -LiteralPath (Join-Path $tree 'crates/mercs-client/native/smacker_helper.c') -Destination "$licences/libsmacker-source/smacker_helper.c"
Copy-Item -LiteralPath (Join-Path $tree 'tools/smacker/build-helper.cmd') -Destination "$licences/libsmacker-source/build-helper.cmd"
Copy-Item -LiteralPath (Join-Path $tree 'third_party/libsmacker/COPYING') -Destination "$licences/COPYING.libsmacker"
Copy-Item -LiteralPath (Join-Path $tree 'third_party/libopus/COPYING') -Destination "$licences/COPYING.libopus"
# FSR (ADR 0186): the client's fsr.wgsl is a port of AMD's ffx_fsr1.h, MIT.
Copy-Item -LiteralPath (Join-Path $tree 'third_party/fidelityfx-fsr/LICENSE.txt') -Destination "$licences/LICENSE.fidelityfx-fsr"
# SMAA (ADR 0187): smaa.wgsl is a port of SMAA.hlsl and the client compiles
# its two lookup tables in, MIT.
Copy-Item -LiteralPath (Join-Path $tree 'third_party/smaa/LICENSE.txt') -Destination "$licences/LICENSE.smaa"

# Nothing of the original's may travel: no archive, video or save.
$forbidden = @(Get-ChildItem -LiteralPath $Output -Recurse -File -Force | Where-Object { $_.Extension.ToLowerInvariant() -in @('.prj','.smk','.mercs','.sfl','.map') })
if ($forbidden.Count) { throw "Original files must not be packaged: $($forbidden[0].FullName)" }

$all = FolderBytes $Output
$manifest.total = $all
[IO.File]::WriteAllText((Join-Path $Output 'package.json'), ($manifest | ConvertTo-Json -Depth 6))
$folders = ($manifest.folders.Keys | ForEach-Object { '{0} {1:N1} MiB' -f $_, ($manifest.folders[$_].bytes / 1MB) }) -join ', '
Write-Host ("packaged {0} into {1}: {2} files, {3:N1} MiB ({4}); helper from {5}" -f $Name, $Output, $all.files, ($all.bytes / 1MB), $folders, $manifest.helper.how)
