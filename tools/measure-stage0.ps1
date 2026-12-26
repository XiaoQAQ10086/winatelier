param(
    [string]$Exe = (Join-Path $PSScriptRoot '..\target\release\winatelier.exe'),
    [int]$Runs = 3,
    [int]$SettleSeconds = 5,
    [int]$MeasureSeconds = 300,
    [string]$OutFile = (Join-Path $PSScriptRoot '..\docs\stage0-measurement.json')
)

$ErrorActionPreference = 'Stop'
$Exe = [IO.Path]::GetFullPath($Exe)
if (-not (Test-Path -LiteralPath $Exe)) { throw "exe not found: $Exe" }
$logicalCpus = [Environment]::ProcessorCount
$procName = [IO.Path]::GetFileNameWithoutExtension($Exe)
$rows = @()

function Wait-File([string]$path, [int]$timeoutMs) {
    $sw = [Diagnostics.Stopwatch]::StartNew()
    while ($sw.ElapsedMilliseconds -lt $timeoutMs) {
        if (Test-Path -LiteralPath $path) { return $true }
        Start-Sleep -Milliseconds 5
    }
    return $false
}

for ($run = 1; $run -le $Runs; $run++) {
    $ready = Join-Path $env:TEMP ("winatelier-stage0-ready-{0}-{1}.txt" -f $PID, $run)
    if (Test-Path -LiteralPath $ready) { Remove-Item -LiteralPath $ready -Force }

    $psi = New-Object System.Diagnostics.ProcessStartInfo
    $psi.FileName = $Exe
    $psi.WorkingDirectory = Split-Path -Parent $Exe
    $psi.UseShellExecute = $false
    $psi.EnvironmentVariables['WINATELIER_STAGE0_READY_FILE'] = $ready
    # Measurement needs "close window" to really exit (no tray icon in the way).
    $psi.EnvironmentVariables['WINATELIER_EXIT_ON_CLOSE'] = '1'

    $sw = [Diagnostics.Stopwatch]::StartNew()
    $p = [Diagnostics.Process]::Start($psi)
    $deadline = (Get-Date).AddSeconds(30)
    $windowMs = $null
    while ((Get-Date) -lt $deadline) {
        $p.Refresh()
        if ($p.MainWindowHandle -ne 0) { $windowMs = $sw.Elapsed.TotalMilliseconds; break }
        if ($p.HasExited) { break }
        Start-Sleep -Milliseconds 10
    }
    $readyOk = $false
    $readyMs = $null
    if ((-not (Test-Path -LiteralPath $ready)) -and $windowMs) { $null = Wait-File $ready 2000 }
    if (Test-Path -LiteralPath $ready) {
        $readyOk = $true
        $readyMs = [double]((Get-Content -LiteralPath $ready -TotalCount 1).Trim())
    }
    if ($p.HasExited) { throw "run ${run}: process exited early, code=$($p.ExitCode)" }

    Start-Sleep -Seconds $SettleSeconds
    $p.Refresh()
    $wsBefore = $p.WorkingSet64
    $privBefore = $p.PrivateMemorySize64
    $handlesBefore = $p.HandleCount
    $threadsBefore = $p.Threads.Count
    $cpu0 = $p.TotalProcessorTime.TotalSeconds
    $t0 = Get-Date
    Start-Sleep -Seconds $MeasureSeconds
    $p.Refresh()
    $elapsed = ((Get-Date) - $t0).TotalSeconds
    $cpu1 = $p.TotalProcessorTime.TotalSeconds
    $cpuPct = if ($elapsed -gt 0) { (($cpu1 - $cpu0) / $elapsed / $logicalCpus) * 100 } else { $null }

    # Task Manager's default "Memory" column = private working set (the app's own pages).
    $privateWsMb = $null
    try {
        $c = Get-Counter -Counter ('\Process({0})\Working Set - Private' -f $procName) -ErrorAction Stop
        $privateWsMb = [math]::Round([double]$c.CounterSamples[0].CookedValue / 1MB, 1)
    } catch { }

    # children (if any) included in working set
    $children = @(Get-CimInstance Win32_Process -Filter "ParentProcessId=$($p.Id)" -ErrorAction SilentlyContinue)
    $childWs = 0
    foreach ($c in $children) {
        $cp = Get-Process -Id $c.ProcessId -ErrorAction SilentlyContinue
        if ($cp) { $childWs += $cp.WorkingSet64 }
    }

    $windowBeforeClose = $p.MainWindowHandle
    $closeOk = $p.CloseMainWindow()
    if (-not $p.WaitForExit(5000)) { try { $p.Kill() } catch {} ; $exitOk = $false } else { $exitOk = $true }
    Start-Sleep -Milliseconds 300
    $residue = @(Get-Process -Name $procName -ErrorAction SilentlyContinue).Count

    $row = [pscustomobject]@{
        run = $run
        startup_ready_ms = if ($readyMs) { [math]::Round($readyMs, 1) } else { $null }
        startup_window_ms = if ($windowMs) { [math]::Round($windowMs, 1) } else { $null }
        working_set_mb = [math]::Round($wsBefore / 1MB, 1)
        private_working_set_mb = $privateWsMb
        private_mb = [math]::Round($privBefore / 1MB, 1)
        children = $children.Count
        child_working_set_mb = [math]::Round($childWs / 1MB, 1)
        handles = $handlesBefore
        threads = $threadsBefore
        idle_cpu_pct = [math]::Round($cpuPct, 3)
        window_before_close = $windowBeforeClose
        close_main_window_returned = $closeOk
        exit_clean = $exitOk -and ($residue -eq 0)
        residue = $residue
    }
    $rows += $row
    $row | Format-Table -AutoSize
    if (Test-Path -LiteralPath $ready) { Remove-Item -LiteralPath $ready -Force }
    if (-not $p.HasExited) { try { $p.Kill() } catch {} }
}

$pwsValues = @($rows | ForEach-Object { $_.private_working_set_mb } | Where-Object { $null -ne $_ })
$avgPrivateWs = if ($pwsValues.Count -gt 0) { [math]::Round(($pwsValues | Measure-Object -Average).Average, 1) } else { $null }

$summary = [ordered]@{
    when = (Get-Date).ToString('s')
    exe = $Exe
    logical_cpus = $logicalCpus
    runs = $Runs
    settle_seconds = $SettleSeconds
    measure_seconds = $MeasureSeconds
    avg_idle_cpu_pct = [math]::Round(($rows | Measure-Object idle_cpu_pct -Average).Average, 3)
    avg_working_set_mb = [math]::Round(($rows | Measure-Object working_set_mb -Average).Average, 1)
    avg_private_working_set_mb = $avgPrivateWs
    avg_startup_ready_ms = [math]::Round(($rows | Measure-Object startup_ready_ms -Average).Average, 1)
    avg_startup_window_ms = [math]::Round(($rows | Measure-Object startup_window_ms -Average).Average, 1)
    all_exit_clean = (@($rows | Where-Object { -not $_.exit_clean }).Count -eq 0)
    rows = $rows
}
$summary | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath $OutFile -Encoding UTF8
Write-Host ""
Write-Host "wrote $OutFile"
