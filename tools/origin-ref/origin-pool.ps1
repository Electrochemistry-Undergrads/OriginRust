# A pool of warm Origin instances that run lines scripts from a job queue, so that callers do not wait for
# Origin to start (4 to 7 s) or for each other. See README.md, "Origin pool".
#
#   .\origin-pool.ps1 start [-Workers 5]     start the workers (hidden; each owns one Origin)
#   .\origin-pool.ps1 status                 workers, queue length, jobs done
#   .\origin-pool.ps1 stop                   let the running jobs finish, then close the pool's own Origins
#   .\origin-pool.ps1 run -Script a.lines.txt[,b.lines.txt,...] [-OutDir DIR] [-WorkDir DIR] [-TimeoutSec 60] [-Fresh]
#
# run-labtalk-safe.ps1 hands its script to the pool by itself when the pool is up, so existing callers need no change.
# Only Origins that a worker started are ever closed. All worktrees on the computer share one pool.
param(
    [Parameter(Mandatory = $true, Position = 0)][ValidateSet('start', 'stop', 'status', 'run', 'worker')][string]$Cmd,
    [int]$Workers = 5,
    [string[]]$Script,
    # With -OutDir every script's output goes to <OutDir>\<script name without .lines.txt>.out instead of the console.
    [string]$OutDir = '',
    [string]$WorkDir = '.',
    [int]$TimeoutSec = 240,
    # Run the job in an Origin that has run no other job (for scripts that depend on the state of a new session).
    [switch]$Fresh,
    [int]$Id = 0,
    # A worker closes its Origin and ends after this many minutes without a job.
    [int]$IdleMinutes = 45,
    # A worker replaces its Origin after this many jobs.
    [int]$JobsPerOrigin = 40
)
$ErrorActionPreference = 'Stop'
$root = Join-Path $env:LOCALAPPDATA 'Temp\argos-origin-pool'
$pending = Join-Path $root 'pending'; $done = Join-Path $root 'done'; $beat = Join-Path $root 'workers'
foreach ($d in $root, $pending, $done, $beat) { [void](New-Item -ItemType Directory -Force $d) }
$stopFile = Join-Path $root 'stop'
$utf8 = New-Object Text.UTF8Encoding($false)
$inv = [Globalization.CultureInfo]::InvariantCulture

function Get-LiveWorkers {
    @(Get-ChildItem $beat -Filter '*.json' -ErrorAction SilentlyContinue | ForEach-Object {
            try { $w = [IO.File]::ReadAllText($_.FullName) | ConvertFrom-Json } catch { return }
            $p = Get-Process -Id $w.pid -ErrorAction SilentlyContinue
            # The start time tells a worker from a later process that was given the same id.
            if ($p -and $p.StartTime.ToUniversalTime().ToString('o') -eq $w.started) { $w } else { Remove-Item $_.FullName -Force -ErrorAction SilentlyContinue }
        })
}
function Write-Atomic([string]$path, [string]$text) {
    $tmp = "$path.$PID.tmp"; [IO.File]::WriteAllText($tmp, $text, $utf8)
    if (Test-Path -LiteralPath $path) { [IO.File]::Replace($tmp, $path, [NullString]::Value) } else { [IO.File]::Move($tmp, $path) }
}

if ($Cmd -eq 'status') {
    $live = @(Get-LiveWorkers)
    "workers: $($live.Count)"
    $live | Sort-Object id | ForEach-Object { "  worker $($_.id): pid $($_.pid), Origin pid $($_.origin), $($_.state), $($_.jobs) jobs" }
    "jobs waiting or running: $(@(Get-ChildItem $pending -Filter *.job).Count)"
    exit 0
}
if ($Cmd -eq 'stop') {
    [IO.File]::WriteAllText($stopFile, 'stop')
    $deadline = (Get-Date).AddSeconds(90)
    while (@(Get-LiveWorkers).Count -and (Get-Date) -lt $deadline) { Start-Sleep -Milliseconds 300 }
    $left = @(Get-LiveWorkers).Count
    if ($left) { "$left workers are still finishing a job; they stop after it" } else { Remove-Item $stopFile -Force -ErrorAction SilentlyContinue; 'pool stopped' }
    exit 0
}
if ($Cmd -eq 'start') {
    Remove-Item $stopFile -Force -ErrorAction SilentlyContinue
    $live = @(Get-LiveWorkers | ForEach-Object id)
    for ($k = 1; $k -le $Workers; $k++) {
        if ($live -contains $k) { continue }
        Start-Process powershell -WindowStyle Hidden -ArgumentList @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', "`"$PSCommandPath`"", 'worker', '-Id', $k, '-IdleMinutes', $IdleMinutes, '-JobsPerOrigin', $JobsPerOrigin)
    }
    $deadline = (Get-Date).AddSeconds(60)
    while (@(Get-LiveWorkers | Where-Object { $_.state -ne 'starting' }).Count -lt $Workers -and (Get-Date) -lt $deadline) { Start-Sleep -Milliseconds 300 }
    & $PSCommandPath status
    exit 0
}
if ($Cmd -eq 'run') {
    if (-not $Script) { throw 'give -Script' }
    $jobs = foreach ($s in $Script) {
        $path = (Resolve-Path $s).Path
        $name = '{0:D19}-{1}' -f [DateTime]::UtcNow.Ticks, [Guid]::NewGuid().ToString('N')
        $job = @{ script = $path; text = [IO.File]::ReadAllText($path); work = (Resolve-Path $WorkDir).Path.TrimEnd('\') + '\'
            timeout = $TimeoutSec; fresh = [bool]$Fresh
        }
        Write-Atomic (Join-Path $pending "$name.job") ($job | ConvertTo-Json -Compress)
        @{ name = $name; out = (Join-Path $done "$name.out"); label = [IO.Path]::GetFileName($path) -replace '\.lines\.txt$|\.txt$', '' }
    }
    $lost = 0
    try {
        foreach ($j in $jobs) {
            while (-not (Test-Path -LiteralPath $j.out)) {
                if (-not @(Get-LiveWorkers).Count -and -not (Test-Path -LiteralPath $j.out)) { $lost++; break }
                for ($i = 0; $i -lt 20 -and -not (Test-Path -LiteralPath $j.out); $i++) { Start-Sleep -Milliseconds 50 }
            }
            $text = if (Test-Path -LiteralPath $j.out) { [IO.File]::ReadAllLines($j.out, $utf8) } else { '#EXC the Origin pool ended before the job finished' }
            if ($OutDir) { [IO.File]::WriteAllLines((Join-Path (Resolve-Path $OutDir).Path "$($j.label).out"), [string[]]$text, $utf8) } else { $text }
        }
    } finally {
        foreach ($j in $jobs) { foreach ($f in (Join-Path $pending "$($j.name).job"), $j.out) { Remove-Item -LiteralPath $f -Force -ErrorAction SilentlyContinue } }
    }
    if ($lost) { exit 1 }
    exit 0
}

# ---------------------------------------------------------------------------------------------- worker
$me = Get-Process -Id $PID
$info = @{ id = $Id; pid = $PID; started = $me.StartTime.ToUniversalTime().ToString('o'); origin = 0; state = 'starting'; jobs = 0 }
$infoPath = Join-Path $beat "$Id.json"
function Set-State([string]$state) { $info.state = $state; Write-Atomic $infoPath ($info | ConvertTo-Json -Compress) }
$script:origin = $null
$script:used = 0
Add-Type @"
using System; using System.Text; using System.Collections.Generic; using System.Runtime.InteropServices;
public static class PoolWin {
  delegate bool P(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumWindows(P p, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumChildWindows(IntPtr h, P p, IntPtr l);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  static string Text(IntPtr h) { var s = new StringBuilder(1024); GetWindowText(h, s, 1024); return s.ToString().Trim(); }
  // The dialog that a process shows, or zero.
  public static IntPtr Dialog(uint pid) { IntPtr found = IntPtr.Zero; EnumWindows((h, l) => { uint q; GetWindowThreadProcessId(h, out q);
    if (q != pid || !IsWindowVisible(h)) return true; var c = new StringBuilder(64); GetClassName(h, c, 64);
    if (c.ToString() != "#32770") return true; found = h; return false; }, IntPtr.Zero); return found; }
  // Its title and what it says: a message box's text, or the message line of an X-Function's window (its last text).
  public static string Says(IntPtr d) { string box = "", last = ""; EnumChildWindows(d, (h, l) => { var t = Text(h); if (t == "" || !IsWindowVisible(h)) return true;
    var c = new StringBuilder(64); GetClassName(h, c, 64); if (c.ToString() == "Static" && t.Length > box.Length) box = t; if (c.ToString() != "Button") last = t; return true; }, IntPtr.Zero);
    return (Text(d) + " | " + last + (box != last ? " | " + box : "")).Replace("\r", " ").Replace("\n", " "); }
  public static void Cancel(IntPtr d) { PostMessage(d, 0x0111, (IntPtr)2, IntPtr.Zero); }
  public static void Close(IntPtr d) { PostMessage(d, 0x0010, IntPtr.Zero, IntPtr.Zero); }
}
"@
# The watchdog. A command that is refused often opens a window that waits for a click: when this worker's Origin shows
# a dialog and uses no processor time for 1.5 s, what the dialog says is kept (`#DIALOG` line) and it is cancelled, so
# the command returns. A command that has not returned in time for another reason costs the Origin.
$watch = [hashtable]::Synchronized(@{ deadline = [DateTime]::MaxValue; pid = 0; killed = $false; stop = $false; said = [Collections.ArrayList]::Synchronized((New-Object Collections.ArrayList)) })
$dog = [powershell]::Create()
[void]$dog.AddScript({ param($w)
        $cpu = -1.0; $still = 0; $asked = 0
        while (-not $w.stop) {
            Start-Sleep -Milliseconds 250
            if ($w.pid) {
                $d = [PoolWin]::Dialog([uint32]$w.pid)
                if ($d -eq [IntPtr]::Zero) { $still = 0; $asked = 0 } else {
                    $now = try { (Get-Process -Id $w.pid -ErrorAction Stop).TotalProcessorTime.TotalMilliseconds } catch { -1.0 }
                    if ($now - $cpu -lt 20) { $still++ } else { $still = 0 }
                    $cpu = $now
                    if ($still -ge 6) {
                        if ($asked -eq 0) { [void]$w.said.Add([PoolWin]::Says($d)) }
                        if ($asked -lt 2) { [PoolWin]::Cancel($d) } else { [PoolWin]::Close($d) }
                        $asked++; $still = 3
                    }
                }
            }
            if ($w.pid -and [DateTime]::UtcNow -gt $w.deadline) {
                $w.killed = $true; try { Stop-Process -Id $w.pid -Force } catch {}
                $w.deadline = [DateTime]::MaxValue
            }
        } }).AddArgument($watch)
[void]$dog.BeginInvoke()

. (Join-Path $PSScriptRoot 'origin-start.ps1')
function Start-Origin {
    # A worker that cannot start Origin now tries again later: one that gave up would leave the pool smaller for hours.
    for ($n = 1; ; $n++) {
        try { $script:origin, $own = Start-OwnOrigin; break } catch {
            [IO.File]::AppendAllText((Join-Path $root "worker$Id.log"), "$((Get-Date).ToString('s')) start $n failed: $_`n")
            if ($n -ge 10 -or (Test-Path $stopFile)) { throw }
            Start-Sleep -Seconds (5 * $n)
        }
    }
    $watch.killed = $false; $watch.pid = $own; $info.origin = $own; $script:used = 0
}
function Stop-Origin {
    $watch.deadline = [DateTime]::UtcNow.AddSeconds(15)
    if ($script:origin) {
        if (-not $watch.killed) { try { [void]$script:origin.Exit() } catch {} }
        try { [void][Runtime.InteropServices.Marshal]::ReleaseComObject($script:origin) } catch {}
        $script:origin = $null
    }
    $own = $watch.pid
    for ($i = 0; $i -lt 40 -and $own -and (Get-Process -Id $own -ErrorAction SilentlyContinue); $i++) { Start-Sleep -Milliseconds 100 }
    if ($own) { Stop-Process -Id $own -Force -ErrorAction SilentlyContinue }
    $watch.pid = 0; $watch.deadline = [DateTime]::MaxValue; $info.origin = 0
}

# Runs the lines. In a script of origin_cases.py (sections that start with an octag$ line) a command that hangs costs
# its own case only: Origin starts again, the setup and the books are made again and the next case goes on.
function Invoke-Lines($job, $w) {
    $origin = $script:origin
    $lines = $job.text -split "`r?`n"
    $common = New-Object Collections.Generic.List[string]; $kind = 'PRE'; $skip = $false
    foreach ($l in $lines) {
        if ($watch.killed -and -not $skip) {
            $w.WriteLine('#TIMEOUT the previous command did not return; Origin was closed')
            if ($kind -ne 'CASE') { return }
            $skip = $true
        }
        if ($l.Trim() -eq '') { continue }
        if ($l.StartsWith('octag$ = "')) {
            $kind = ($l.Substring(10) -split '[ "]')[0]
            if ($skip) {
                Stop-Origin; Start-Origin; $origin = $script:origin; $skip = $false
                foreach ($c in $common) { $watch.deadline = [DateTime]::UtcNow.AddSeconds($job.timeout); [void]$origin.Execute($c) }
            }
        } elseif ($skip) { continue }
        if ($kind -in 'PRE', 'SETUP', 'BOOK' -and $l[0] -notin '?', '$', '#') { $common.Add($l.Replace('%WORK%', $job.work)) }
        $watch.deadline = [DateTime]::UtcNow.AddSeconds($job.timeout)
        $c = $l[0]
        if ($c -eq '?') {
            $v = $l.Substring(1).Trim()
            try { $w.WriteLine("$v = " + ([double]$origin.LTVar($v)).ToString('R', $inv)) } catch { $w.WriteLine("$v = ERR $_") }
        } elseif ($c -eq '$') {
            $v = $l.Substring(1).Trim()
            try { $w.WriteLine("$v = " + $origin.LTStr($v)) } catch { $w.WriteLine("$v = ERR $_") }
        } elseif ($c -eq '#') {
            $sh = $l.Substring(1).Trim()
            try { $r = [System.__ComObject].InvokeMember('GetWorksheet', [Reflection.BindingFlags]::InvokeMethod, $null, $origin, @($sh)) } catch { $w.WriteLine("#ERR $sh $_"); continue }
            if ($r -isnot [Array]) { $w.WriteLine("#NOARRAY $sh"); continue }
            $rows = $r.GetLength(0); $cols = $r.GetLength(1); $l0 = $r.GetLowerBound(0); $l1 = $r.GetLowerBound(1)
            $w.WriteLine("#SHEET $sh $rows $cols")
            for ($i = $l0; $i -lt $l0 + $rows; $i++) {
                $cells = for ($j = $l1; $j -lt $l1 + $cols; $j++) { $x = $r[$i, $j]; if ($x -is [DBNull] -or $null -eq $x) { '' } elseif ($x -is [double]) { $x.ToString('R', $inv) } else { [string]$x } }
                $w.WriteLine($cells -join "`t")
            }
        } else {
            try { $ok = $origin.Execute($l.Replace('%WORK%', $job.work)); $w.WriteLine("[$ok] $l") } catch { $w.WriteLine("[ERR] $l  $_") }
            while ($watch.said.Count) { $w.WriteLine("#DIALOG $($watch.said[0])"); $watch.said.RemoveAt(0) }
        }
    }
    if ($watch.killed -and -not $skip) { $w.WriteLine('#TIMEOUT the previous command did not return; Origin was closed') }
}

try {
    Set-State 'starting'
    Start-Origin
    Set-State 'idle'
    $idleSince = [DateTime]::UtcNow
    while (-not (Test-Path $stopFile) -and ([DateTime]::UtcNow - $idleSince).TotalMinutes -lt $IdleMinutes) {
        # A job belongs to the worker that has its file open; nobody else can open it. (Renaming the file is no claim:
        # two processes can both succeed in renaming one file to the same name.) If the worker dies the job is free again.
        $mine = $null; $claim = $null
        foreach ($f in [IO.Directory]::GetFiles($pending, '*.job') | Sort-Object) {
            try { $claim = New-Object IO.FileStream($f, [IO.FileMode]::Open, [IO.FileAccess]::Read, [IO.FileShare]::Delete); $mine = $f; break } catch {}
        }
        if (-not $mine) { Start-Sleep -Milliseconds 60; continue }
        $name = [IO.Path]::GetFileNameWithoutExtension($mine)
        $part = Join-Path $done "$name.$PID.part"
        $w = New-Object IO.StreamWriter($part, $false, $utf8)
        try {
            $job = (New-Object IO.StreamReader($claim, $utf8)).ReadToEnd() | ConvertFrom-Json
            if ($script:used -gt 0 -and ($job.fresh -or $script:used -ge $JobsPerOrigin)) { Stop-Origin }
            if (-not $script:origin) { Start-Origin }
            Set-State "running $([IO.Path]::GetFileName($job.script))"
            Invoke-Lines $job $w
            # An empty project and no session variables for the next job (measured: `del -ra *` is the command that
            # removes numbers, strings, trees and ranges alike; a tree left behind changed a later fit). A job that ends in a state this cannot clear gets a new Origin.
            $watch.deadline = [DateTime]::UtcNow.AddSeconds(20)
            $clean = $false
            if (-not $watch.killed) { try { $clean = $script:origin.Execute('doc -s; doc -n; del -r *; del -ra *;') } catch {} }
            $script:used++; $info.jobs++
            if ($job.fresh -or -not $clean -or $watch.killed) { Stop-Origin }
        } catch { $w.WriteLine("#EXC $_"); try { Stop-Origin } catch {} } finally {
            $watch.deadline = [DateTime]::MaxValue
            $w.Close()
            if ([IO.File]::Exists($mine)) { [IO.File]::Move($part, (Join-Path $done "$name.out")) } else { [IO.File]::Delete($part) }   # the caller gave up
            try { [IO.File]::Delete($mine) } catch {}   # while it is still open here, so that no other worker can take it
            $claim.Dispose()
        }
        # The next Origin starts now, not when the next job is already waiting.
        if (-not $script:origin) { Set-State 'starting'; Start-Origin }
        Set-State 'idle'
        $idleSince = [DateTime]::UtcNow
    }
} catch { [IO.File]::AppendAllText((Join-Path $root "worker$Id.log"), "$((Get-Date).ToString('s')) $_`n") } finally {
    try { Stop-Origin } catch {}
    $watch.stop = $true
    Remove-Item -LiteralPath $infoPath -Force -ErrorAction SilentlyContinue
}
