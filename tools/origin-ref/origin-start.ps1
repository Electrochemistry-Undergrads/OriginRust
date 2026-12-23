# Dot-source this, then `$origin, $originPid = Start-OwnOrigin`: starts one Origin through COM and says which process
# it is. The new process is found by comparing the process list, so only one script on the computer may be starting
# Origin at a time; the lock below is held for the start only (4 to 7 s), not while Origin works.
function Start-OwnOrigin([int]$Tries = 4) {
    $gate = New-Object System.Threading.Mutex($false, 'Global\ArgosOriginStart')
    try { $held = $gate.WaitOne([TimeSpan]::FromMinutes(3)) } catch [System.Threading.AbandonedMutexException] { $held = $true }
    if (-not $held) { $gate.Dispose(); throw 'another script has been starting Origin for 3 minutes' }
    try {
        for ($try = 1; ; $try++) {
            $before = @(Get-Process -Name 'Origin*' -ErrorAction SilentlyContinue | ForEach-Object Id)
            try { $o = New-Object -ComObject Origin.Application; break } catch { if ($try -ge $Tries) { throw }; Start-Sleep -Seconds (3 * $try) }
        }
        $new = @(Get-Process -Name 'Origin*' -ErrorAction SilentlyContinue | Where-Object { $before -notcontains $_.Id } | ForEach-Object Id)
        if ($new.Count -ne 1) {
            try { [void]$o.Exit() } catch {}
            throw "cannot tell which Origin was just started (new: $($new -join ','))"
        }
        return $o, $new[0]
    } finally { $gate.ReleaseMutex(); $gate.Dispose() }
}
