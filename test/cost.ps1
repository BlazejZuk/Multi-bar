# What Multi-bar and Windows' own window manager (dwm.exe) cost right now, on a real PC:
#   powershell -ExecutionPolicy Bypass -File test\cost.ps1 [seconds] [name of the program]
# Processor time in percent of one core, graphics card in percent of its busiest part, memory in MB.
# dwm.exe does the work of putting all windows on the screen, so compare it with the bars closed or without a moving background.
param([int]$Seconds = 20, [string]$Name = 'MultiBar')
function Times {   # 100 ns units; these classes have English names on every Windows
    $all = @{}
    Get-CimInstance Win32_PerfRawData_PerfProc_Process | Where-Object { $_.Name -match "^($Name|dwm)(#\d+)?$" } |
        ForEach-Object { $all["$($_.Name -replace '#.*') $($_.IDProcess)"] = @([double]$_.PercentProcessorTime, [double]$_.Timestamp_Sys100NS, [double]$_.WorkingSetPrivate) }
    $all
}
$before = Times
$gpu = @{}; $looks = 0
$until = (Get-Date).AddSeconds($Seconds)
while ((Get-Date) -lt $until) {
    $looks++
    Get-CimInstance Win32_PerfFormattedData_GPUPerformanceCounters_GPUEngine -ErrorAction SilentlyContinue | ForEach-Object {
        if ($_.Name -match '^pid_(\d+)_.*engtype_(.*)$' -and $_.UtilizationPercentage -gt 0) { $gpu["$($Matches[1]) $($Matches[2])"] += [double]$_.UtilizationPercentage }
    }
    Start-Sleep -Milliseconds 900
}
$after = Times
foreach ($k in $after.Keys | Sort-Object) {
    if (-not $before.ContainsKey($k)) { continue }
    $id = $k.Split(' ')[1]
    $cpu = 100 * ($after[$k][0] - $before[$k][0]) / ($after[$k][1] - $before[$k][1])
    $g = ($gpu.Keys | Where-Object { $_.StartsWith("$id ") } | ForEach-Object { $gpu[$_] / $looks } | Measure-Object -Maximum).Maximum
    '{0,-18} processor {1,6:N2} %   graphics {2,6:N2} %   memory {3,6:N1} MB' -f $k, $cpu, [double]$g, ($after[$k][2] / 1MB)
}
