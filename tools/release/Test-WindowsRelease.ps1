# Audit a disposable, unpacked Windows candidate and its installer.
# This never starts a game binary, signs anything, or changes Defender settings.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Runtime,
    [Parameter(Mandatory)][string]$Package,
    [ValidatePattern('^[a-fA-F0-9]{64}$')][string]$SignerSha256,
    [switch]$Scan
)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

function Get-ReleaseDirectory([string]$Path) {
    $dir = Get-Item -LiteralPath $Path -Force
    if (!$dir.PSIsContainer -or $dir.PSProvider.Name -ne 'FileSystem' -or
        ($dir.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
        throw 'Supply a local, unpacked candidate directory without links.'
    }
    return $dir.FullName
}
function Get-CandidateHash([string]$Path) {
    $file = Get-Item -LiteralPath $Path -Force
    if ($file.PSIsContainer -or ($file.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
        throw 'A candidate executable is missing or linked.'
    }
    return (Get-FileHash -Algorithm SHA256 -LiteralPath $file.FullName).Hash
}

$runtimeRoot = Get-ReleaseDirectory $Runtime
$packageRoot = Get-ReleaseDirectory $Package
$files = [ordered]@{}
foreach ($name in 'launcher','update','client','server','bot','smacker','addons') {
    $files["runtime/mercs-$name.exe"] = Join-Path $runtimeRoot "mercs-$name.exe"
}
foreach ($name in 'OpenMercs-Setup.exe','mercs-update.exe') {
    $files["package/$name"] = Join-Path $packageRoot $name
}

$hashes = @{}
$blocked = $false
foreach ($key in $files.Keys) {
    $file = $files[$key]
    $hashes[$key] = Get-CandidateHash $file
    $signature = Get-AuthenticodeSignature -LiteralPath $file
    $leaf = $null
    if ($signature.SignerCertificate) {
        $sha = [Security.Cryptography.SHA256]::Create()
        try {
            $leaf = [BitConverter]::ToString($sha.ComputeHash($signature.SignerCertificate.RawData)).Replace('-','')
        } finally {
            $sha.Dispose()
        }
    }
    $valid = $signature.Status -eq 'Valid' -and $signature.SignatureType -eq 'Authenticode' -and
        $null -ne $signature.TimeStamperCertificate -and $SignerSha256 -and $leaf -eq $SignerSha256
    if (!$valid) { $blocked = $true }
    [pscustomobject]@{
        File = $key
        SHA256 = $hashes[$key]
        Signature = [string]$signature.Status
        CertificateSHA256 = $leaf
        Timestamped = $null -ne $signature.TimeStamperCertificate
        ApprovedPublisher = [bool]$valid
    }
}
if ($blocked) {
    throw 'Windows publisher check failed. Verify the approved certificate, signatures and timestamps. No scan started.'
}
if ($Scan) {
    $status = Get-MpComputerStatus
    if (!$status.AntivirusEnabled -or !$status.RealTimeProtectionEnabled -or $status.DefenderSignaturesOutOfDate) {
        throw 'Defender must be active and up to date for this scan.'
    }
    $start = Get-Date
    foreach ($file in $files.Values) {
        Start-MpScan -ScanType CustomScan -ScanPath $file -ErrorAction Stop
    }
    # Use a clean test VM. Any detection during the check needs review.
    $alerts = @(Get-MpThreatDetection | Where-Object InitialDetectionTime -ge $start)
    if ($alerts.Count) { throw 'Defender reported a detection. Stop and review Protection History.' }
    Write-Verbose "Defender custom scans finished with intelligence $($status.AntivirusSignatureVersion)."
}
foreach ($key in $files.Keys) {
    if ((Get-CandidateHash $files[$key]) -ne $hashes[$key]) { throw "Candidate changed during review ($key)." }
}
