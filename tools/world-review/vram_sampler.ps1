param(
    [Parameter(Mandatory)][int]$ProcessId,
    [Parameter(Mandatory)][string]$Out,
    [int]$Seconds = 3600,
    [int]$Every = 2
)
# Sample the GPU memory one process holds (dedicated and shared, summed over
# its adapter instances) and the adapter's whole dedicated use, every few
# seconds while the process lives; one CSV line a sample, UTF-8.
$end = (Get-Date).AddSeconds($Seconds)
"time,process_dedicated,process_shared,adapter_dedicated" | Out-File -FilePath $Out -Encoding utf8
while ((Get-Date) -lt $end -and (Get-Process -Id $ProcessId -ErrorAction SilentlyContinue)) {
    try {
        $s = Get-Counter -ErrorAction Stop -Counter @(
            "\GPU Process Memory(pid_$($ProcessId)_*)\Dedicated Usage",
            "\GPU Process Memory(pid_$($ProcessId)_*)\Shared Usage",
            "\GPU Adapter Memory(*)\Dedicated Usage")
        $d = ($s.CounterSamples | Where-Object { $_.Path -like '*process memory*dedicated usage' } | Measure-Object CookedValue -Sum).Sum
        $h = ($s.CounterSamples | Where-Object { $_.Path -like '*process memory*shared usage' } | Measure-Object CookedValue -Sum).Sum
        $a = ($s.CounterSamples | Where-Object { $_.Path -like '*adapter memory*dedicated usage' } | Measure-Object CookedValue -Maximum).Maximum
        "$(Get-Date -Format o),$d,$h,$a" | Out-File -FilePath $Out -Encoding utf8 -Append
    } catch {
        "$(Get-Date -Format o),,,," | Out-File -FilePath $Out -Encoding utf8 -Append
    }
    Start-Sleep -Seconds $Every
}
