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
            try { $o = New-Object -ComObject Origin.Application } catch { if ($try -ge $Tries) { throw }; Start-Sleep -Seconds (3 * $try); continue }
            $new = @(Get-Process -Name 'Origin*' -ErrorAction SilentlyContinue | Where-Object { $before -notcontains $_.Id } | ForEach-Object Id)
            if ($new.Count -eq 1) { return $o, $new[0] }
            # Another Origin appeared in the same seconds (one opened by hand, or one that a failed try started late).
            # Which one is ours cannot be said, so ours is asked to exit through its own COM object and is started again;
            # the other one is not touched.
            try { [void]$o.Exit() } catch {}
            try { [void][Runtime.InteropServices.Marshal]::ReleaseComObject($o) } catch {}
            if ($try -ge $Tries) { throw "cannot tell which Origin was just started (new: $($new -join ','))" }
            for ($i = 0; $i -lt 50 -and @($new | Where-Object { Get-Process -Id $_ -ErrorAction SilentlyContinue }).Count -eq $new.Count; $i++) { Start-Sleep -Milliseconds 200 }
        }
    } finally { $gate.ReleaseMutex(); $gate.Dispose() }
}
