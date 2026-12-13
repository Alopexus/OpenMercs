param([string]$Target = 'out/m7-target', [string]$Output = 'out/m7-review-build', [string]$Review = 'docs/REVIEW_M7_PLAYBACK.md')
$ErrorActionPreference = 'Stop'
$helperFiles = @(Get-ChildItem -Path "$Target/release/build/mercs-client-*/out/mercs-smacker.exe")
if ($helperFiles.Count -ne 1) { throw 'Expected exactly one built native helper' }
New-Item -ItemType Directory -Force -Path "$Output/source/libsmacker" | Out-Null
Copy-Item -LiteralPath "$Target/release/mercs-client.exe" -Destination "$Output/mercs-client.exe"
Copy-Item -LiteralPath $helperFiles[0].FullName -Destination "$Output/mercs-smacker.exe"
# Explicit source-only allowlist. Never recurse through asset-cache/ref_env/out.
$sourceFiles = @('smacker.c','smacker.h','smk_bitstream.c','smk_bitstream.h','smk_hufftree.c','smk_hufftree.h','smk_malloc.h','COPYING','README','UPSTREAM.md','PATCHES.md')
foreach ($name in $sourceFiles) {
    Copy-Item -LiteralPath "third_party/libsmacker/$name" -Destination "$Output/source/libsmacker/$name"
}
Copy-Item -LiteralPath 'crates/mercs-client/native/smacker_helper.c' -Destination "$Output/source/smacker_helper.c"
Copy-Item -LiteralPath 'crates/mercs-client/build.rs' -Destination "$Output/source/workspace-build.rs"
Copy-Item -LiteralPath 'tools/smacker/build-helper.cmd' -Destination "$Output/source/build-helper.cmd"
Copy-Item -LiteralPath 'third_party/libsmacker/COPYING' -Destination "$Output/COPYING.libsmacker"
Copy-Item -LiteralPath $Review -Destination "$Output/REVIEW.md"
$files = Get-ChildItem -LiteralPath $Output -Recurse -File | Where-Object { $_.Name -ne 'package-hashes.json' }
if ($files | Where-Object { $_.Extension.ToLowerInvariant() -in @('.smk','.mp4','.wav','.png','.glb','.prj') }) { throw 'Game media must not be packaged' }
$packageRoot = (Resolve-Path -LiteralPath $Output).Path
$files | ForEach-Object { @{ path = $_.FullName.Substring($packageRoot.Length + 1); sha256 = (Get-FileHash -LiteralPath $_.FullName -Algorithm SHA256).Hash.ToLowerInvariant() } } | ConvertTo-Json | Set-Content -LiteralPath "$Output/package-hashes.json" -Encoding UTF8
