# Idle CPU and memory of Breathbar on Windows (SPEC-0033, 3.10, NFR-1): started as
# at login, panel closed, 10 minutes. No administrator rights.
#
#   powershell -ExecutionPolicy Bypass -File scripts\measure-idle.ps1 [program] [opened]
#
# Without a program it measures the installed one. With "opened" it first asks you
# to open and close the panel once, because the page then has more in memory.
# The first of the 121 samples is only the start of the count.
param(
    [string]$Program = '',
    [string]$Opened = '',
    [int]$Samples = 121,
    [int]$Interval = 5,
    [int]$Settle = 60
)
$ErrorActionPreference = 'Stop'
if ($Program -eq 'opened') { $Program = $Opened; $Opened = 'opened' }
if (-not $Program) { $Program = Join-Path $env:LOCALAPPDATA 'Breathbar\breathbar.exe' }
if (-not (Test-Path -LiteralPath $Program -PathType Leaf)) {
    Write-Output 'error: no program to measure; give its path as the first argument'
    exit 1
}
if (Get-Process -Name breathbar -ErrorAction SilentlyContinue) {
    Write-Output 'error: Breathbar is already open; quit it first'
    exit 1
}

# Breathbar and everything it started. Windows uses process numbers again, so a
# child counts only when it is not older than its parent.
function Get-Family([int]$Root) {
    $all = Get-CimInstance -ClassName Win32_Process -Property ProcessId, ParentProcessId, CreationDate, KernelModeTime, UserModeTime
    $family = @($all | Where-Object { $_.ProcessId -eq $Root })
    for ($i = 0; $i -lt $family.Count; $i++) {
        $parent = $family[$i]
        $family += @($all | Where-Object {
                $_.ParentProcessId -eq $parent.ProcessId -and $_.ProcessId -ne $parent.ProcessId -and
                $_.CreationDate -ge $parent.CreationDate
            })
    }
    , $family
}

# The memory that only these processes use, in bytes; $null when one is missing.
function Get-PrivateMemory($Family) {
    $byId = @{}
    # Some computers have no performance counters.
    $counters = Get-CimInstance -ClassName Win32_PerfFormattedData_PerfProc_Process `
        -Property IDProcess, WorkingSetPrivate -ErrorAction SilentlyContinue
    foreach ($row in $counters) { $byId[[int]$row.IDProcess] = $row.WorkingSetPrivate }
    $sum = [double]0
    foreach ($process in $Family) {
        $bytes = $byId[[int]$process.ProcessId]
        if ($null -eq $bytes) { return $null }
        $sum += $bytes
    }
    $sum
}

function Get-Verdict([bool]$Ok) { if ($Ok) { 'PASS' } else { 'FAIL' } }

$app = Start-Process -FilePath $Program -ArgumentList '--login' -PassThru
try {
    Write-Output "Waiting $Settle s for the start to settle..."
    Start-Sleep -Seconds $Settle
    if ($app.HasExited) { Write-Output 'error: Breathbar closed by itself'; exit 1 }
    if ($Opened) {
        Read-Host 'Open the panel, close it again, then press Enter' | Out-Null
        Start-Sleep -Seconds 10
    }

    Write-Output "Measuring for $(($Samples - 1) * $Interval) s..."
    $last = @{}
    $used = [double]0
    $memory = [double]0
    $known = 0
    $clock = [System.Diagnostics.Stopwatch]::StartNew()
    $start = $null
    for ($n = 1; $n -le $Samples; $n++) {
        if ($n -gt 1) { Start-Sleep -Seconds $Interval }
        $family = Get-Family $app.Id
        $now = $clock.Elapsed.TotalSeconds
        if ($family.Count -eq 0) { Write-Output 'error: Breathbar closed by itself'; exit 1 }
        if ($null -eq $start) { $start = $now }
        foreach ($process in $family) {
            # In units of 100 ns.
            $time = [double]$process.KernelModeTime + [double]$process.UserModeTime
            $key = "$($process.ProcessId) $($process.CreationDate.Ticks)"
            # New since the last sample: all of its time belongs to this run.
            if ($n -gt 1) { $used += $time - [double]$last[$key] }
            $last[$key] = $time
        }
        $bytes = Get-PrivateMemory $family
        if ($null -ne $bytes) { $memory += $bytes; $known++ }
    }
    $seconds = $now - $start

    $plain = [System.Globalization.CultureInfo]::InvariantCulture
    Write-Output "Processes seen: $($last.Count)"
    if ($seconds -le 0) { Write-Output 'CPU: unknown' }
    else {
        $cpu = 100 * $used / 1e7 / $seconds
        Write-Output ([string]::Format($plain, '{0}  CPU {1:F3} % of one core (< 1 %)', (Get-Verdict ($cpu -lt 1)), $cpu))
    }
    if ($known -eq 0) { Write-Output 'Memory: unknown' }
    else {
        $mb = $memory / $known / 1MB
        Write-Output ([string]::Format($plain, '{0}  memory {1:F1} MB, private working sets, {2} of {3} samples (< 150 MB)', (Get-Verdict ($mb -lt 150)), $mb, $known, $Samples))
    }
    $system = Get-CimInstance -ClassName Win32_OperatingSystem -Property Caption, Version
    $webview = $null
    foreach ($root in 'HKLM:\SOFTWARE\WOW6432Node', 'HKLM:\SOFTWARE', 'HKCU:\Software') {
        $key = "$root\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}"
        if (-not $webview) { $webview = (Get-ItemProperty -Path $key -Name pv -ErrorAction SilentlyContinue).pv }
    }
    if (-not $webview) { $webview = 'unknown' }
    Write-Output "System: $($system.Caption) $($system.Version)"
    Write-Output "Web view: WebView2 $webview"
}
finally {
    # Ends only the copy that this script started; its web view ends with it.
    if (-not $app.HasExited) { Stop-Process -Id $app.Id -ErrorAction SilentlyContinue }
}
