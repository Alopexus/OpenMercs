# Build the guest-side telemetry shim.
#
# Produces a WAIL32.DLL proxy that Windows 98 will load. Run from anywhere;
# paths are resolved relative to this script.
#
# The build is freestanding: no C runtime, no security cookie, no SSE. The
# linker cannot emit a Windows 9x subsystem version, so pe_target_win9x.py
# rewrites those header fields afterwards. See README.md.

[CmdletBinding()]
param(
    # probe    diagnostic: forwarders plus a marker file, no hook
    # shim     the instrument
    [ValidateSet('probe', 'shim')]
    [string]$Target = 'probe',
    [string]$MsvcRoot = 'C:\Program Files (x86)\Microsoft Visual Studio\18\BuildTools\VC\Tools\MSVC',
    [switch]$Clean
)

$ErrorActionPreference = 'Stop'
$here = Split-Path -Parent $MyInvocation.MyCommand.Path

# The proxy must not land on a base any game module wants. mercsw.dll prefers
# 0x10000000 and the real WAIL32 prefers 0x20000000; a collision would relocate
# the game module and invalidate every address the instrument reads.
$ImageBase = '0x30000000'

if ($Clean) {
    Get-ChildItem $here -Include *.obj, *.dll, *.lib, *.exp -File -ErrorAction SilentlyContinue |
        Remove-Item -Force
    Write-Host 'cleaned'
    return
}

$toolset = Get-ChildItem $MsvcRoot -Directory -ErrorAction SilentlyContinue |
    Sort-Object Name -Descending | Select-Object -First 1
if (-not $toolset) { throw "no MSVC toolset under $MsvcRoot" }
$bin = Join-Path $toolset.FullName 'bin\Hostx64\x86'
$cl = Join-Path $bin 'cl.exe'
$link = Join-Path $bin 'link.exe'
foreach ($t in @($cl, $link)) {
    if (-not (Test-Path $t)) { throw "missing $t" }
}
$env:PATH = "$bin;" + (Join-Path $toolset.FullName 'bin\Hostx64\x64') + ";$env:PATH"
Write-Host "toolset $($toolset.Name)"

# Only the import library is taken from the modern SDK. It supplies names, not
# code, and every function imported here shipped in Windows 95.
$sdkRoot = 'C:\Program Files (x86)\Windows Kits\10\Lib'
$sdk = Get-ChildItem $sdkRoot -Directory -ErrorAction SilentlyContinue |
    Sort-Object Name -Descending | Select-Object -First 1
if (-not $sdk) { throw "no Windows SDK under $sdkRoot" }
$umLib = Join-Path $sdk.FullName 'um\x86'
if (-not (Test-Path (Join-Path $umLib 'kernel32.lib'))) {
    throw "kernel32.lib not found in $umLib"
}
Write-Host "sdk $($sdk.Name)"

Push-Location $here
try {
    $source = "$Target.c"
    $obj = "$Target.obj"
    Write-Host "target $Target"

    # /Zl  no default library reference   /GS- no security cookie
    # /arch:IA32 x87 only; the reference machine is a Pentium II with no SSE
    & $cl /c /O2 /GS- /arch:IA32 /Zl /W4 /nologo $source proxy.c thunks.c
    if ($LASTEXITCODE -ne 0) { throw "compile failed ($LASTEXITCODE)" }

    # LNK4010 is expected and is corrected by the retarget step below.
    # No /FIXED. The base is a preference, not a demand: the DLL must keep its
    # relocations so the loader can place it elsewhere if that address is
    # taken. A /FIXED image that cannot get its base simply fails to load.
    # /SECTION:.rdata,RW is not cosmetic. Modern MSVC merges .idata into a
    # read-only .rdata because the NT loader adjusts page protection before it
    # writes resolved imports. The Windows 9x loader writes the import address
    # table in place, so a read-only IAT makes the image unloadable. Every
    # shipped DLL of the era carries a writable .idata; this is the closest
    # equivalent the current linker offers.
    & $link /DLL /NODEFAULTLIB /ENTRY:DllEntry /MACHINE:X86 `
        /BASE:$ImageBase /SECTION:.rdata,RW `
 /LIBPATH:"$umLib" /OUT:WAIL32.DLL /NOLOGO $obj proxy.obj thunks.obj kernel32.lib user32.lib
    if ($LASTEXITCODE -ne 0) { throw "link failed ($LASTEXITCODE)" }

    python pe_target_win9x.py WAIL32.DLL
    if ($LASTEXITCODE -ne 0) { throw "retarget failed ($LASTEXITCODE)" }
    python verify_proxy.py WAIL32.DLL `
        "..\..\ref_env\installed-tree\Program Files\Activision\Mercenaries Titanium\WAIL32.DLL"
    if ($LASTEXITCODE -ne 0) { throw "verification failed ($LASTEXITCODE)" }

    Write-Host ''
    Write-Host "built tools/telemetry-shim/WAIL32.DLL  (target: $Target)"
    Write-Host 'deploy: rename the original to WAIL32R.DLL, then copy this beside it'
}
finally {
    Pop-Location
}


