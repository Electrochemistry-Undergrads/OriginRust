# A pool of warm Origin instances that run lines scripts from a job queue, so that callers do not wait for
# Origin to start (4 to 7 s) or for each other. See README.md, "Origin pool".
#
#   .\origin-pool.ps1 start [-Workers 10]    start the workers (hidden; each owns one Origin)
#   .\origin-pool.ps1 status                 workers, queue length, jobs done
#   .\origin-pool.ps1 stop                   let the running jobs finish, then close the pool's own Origins
#   .\origin-pool.ps1 run -Script a.lines.txt[,b.lines.txt,...] [-OutDir DIR] [-WorkDir DIR] [-TimeoutSec 60] [-Fresh]
#
# Every worker and its Origin live on a private desktop: their windows are real (menus, dialogs, pictures) but are never
# on the screen and never take the mouse or the keyboard, so window tests run in parallel as well. A line that starts
# with ! says what to do with the dialogs that the next command opens (README.md, "Dialogs without the screen").
#
# run-labtalk-safe.ps1 hands its script to the pool by itself when the pool is up, so existing callers need no change.
# Only Origins that a worker started are ever closed. All worktrees on the computer share one pool.
param(
    [Parameter(Mandatory = $true, Position = 0)][ValidateSet('start', 'stop', 'status', 'run', 'worker')][string]$Cmd,
    [int]$Workers = 10,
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
    Add-Type @"
using System; using System.Text; using System.Runtime.InteropServices;
public static class PoolDesk {
  [StructLayout(LayoutKind.Sequential, CharSet=CharSet.Unicode)] struct SI { public int cb; public string r, desk, title; public int x, y, xs, ys, xc, yc, fill, flags; public short show, r2; public IntPtr r3, i, o, e; }
  [StructLayout(LayoutKind.Sequential)] struct PI { public IntPtr p, t; public int pid, tid; }
  [DllImport("user32.dll", CharSet=CharSet.Unicode, SetLastError=true)] static extern IntPtr CreateDesktop(string n, IntPtr a, IntPtr b, int f, uint acc, IntPtr s);
  [DllImport("kernel32.dll", CharSet=CharSet.Unicode, SetLastError=true)] static extern bool CreateProcess(string a, StringBuilder c, IntPtr p, IntPtr t, bool inh, uint fl, IntPtr env, string dir, ref SI si, out PI pi);
  [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr h);
  // The desktop lives as long as a process uses it; this handle keeps it until the worker does.
  public static void Start(string desk, string cmd) {
    if (CreateDesktop(desk, IntPtr.Zero, IntPtr.Zero, 0, 0x10000000, IntPtr.Zero) == IntPtr.Zero) throw new Exception("CreateDesktop " + Marshal.GetLastWin32Error());
    var si = new SI(); si.cb = Marshal.SizeOf(si); si.desk = "winsta0\\" + desk; PI pi;
    if (!CreateProcess(null, new StringBuilder(cmd), IntPtr.Zero, IntPtr.Zero, false, 0x08000000, IntPtr.Zero, null, ref si, out pi)) throw new Exception("CreateProcess " + Marshal.GetLastWin32Error());
    CloseHandle(pi.p); CloseHandle(pi.t); }
}
"@
    Remove-Item $stopFile -Force -ErrorAction SilentlyContinue
    $live = @(Get-LiveWorkers | ForEach-Object id)
    for ($k = 1; $k -le $Workers; $k++) {
        if ($live -contains $k) { continue }
        [PoolDesk]::Start("ArgosOrigin$k", "powershell.exe -NoProfile -ExecutionPolicy Bypass -File `"$PSCommandPath`" worker -Id $k -IdleMinutes $IdleMinutes -JobsPerOrigin $JobsPerOrigin")
    }
    $deadline = (Get-Date).AddSeconds(150)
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
Add-Type -ReferencedAssemblies System.Drawing @"
using System; using System.Text; using System.Drawing; using System.Collections.Generic; using System.Runtime.InteropServices;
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
  [StructLayout(LayoutKind.Sequential)] struct RECT { public int l, t, r, b; }
  [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] static extern bool IsWindowEnabled(IntPtr h);
  [DllImport("user32.dll")] static extern bool PrintWindow(IntPtr h, IntPtr dc, uint f);
  [DllImport("user32.dll")] static extern int GetDlgCtrlID(IntPtr h);
  [DllImport("user32.dll")] static extern IntPtr GetParent(IntPtr h);
  [DllImport("user32.dll", EntryPoint="GetWindowLongW")] static extern int Style(IntPtr h, int i);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern IntPtr SendMessageTimeout(IntPtr h, uint m, IntPtr w, StringBuilder l, uint f, uint ms, out IntPtr res);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern IntPtr SendMessageTimeout(IntPtr h, uint m, IntPtr w, IntPtr l, uint f, uint ms, out IntPtr res);
  static int Ask(IntPtr h, uint m, int w, int l) { IntPtr r; SendMessageTimeout(h, m, (IntPtr)w, (IntPtr)l, 2, 1500, out r); return r.ToInt32(); }
  static string Get(IntPtr h, uint m, int w) { var s = new StringBuilder(2048); IntPtr r; SendMessageTimeout(h, m, (IntPtr)w, s, 2, 1500, out r); return s.ToString().Replace("\r", " ").Replace("\n", " ").Trim(); }
  static string Class(IntPtr h) { var c = new StringBuilder(80); GetClassName(h, c, 80); return c.ToString(); }
  class C { public IntPtr h; public string cls, text; public RECT r; public string name = ""; }
  // The visible controls in reading order; a control without a text of its own is named by the text to its left.
  static List<C> Controls(IntPtr d) { var all = new List<C>(); EnumChildWindows(d, (h, l) => { RECT r; GetWindowRect(h, out r);
      if (IsWindowVisible(h) && r.r > r.l && r.b > r.t) all.Add(new C { h = h, cls = Class(h), text = Get(h, 0x000D, 2048), r = r }); return true; }, IntPtr.Zero);
    foreach (var c in all) { if (c.cls == "Static" || (c.cls == "Button" && c.text != "")) { c.name = c.text; continue; } int best = int.MaxValue; int mid = (c.r.t + c.r.b) / 2;
      foreach (var s in all) if (s.cls == "Static" && s.text != "" && s.r.t - 4 <= mid && s.r.b + 4 >= mid && s.r.l < c.r.l && c.r.l - s.r.l < best) { best = c.r.l - s.r.l; c.name = s.text; } }
    all.Sort((a, b) => Math.Abs(a.r.t - b.r.t) > 6 ? a.r.t.CompareTo(b.r.t) : a.r.l.CompareTo(b.r.l)); return all; }
  public static string Dump(IntPtr d) { var s = new StringBuilder(); RECT w; GetWindowRect(d, out w); s.Append("DIALOG\t" + Text(d) + "\t" + (w.r - w.l) + "x" + (w.b - w.t) + "\r\n");
    foreach (var c in Controls(d)) { string kind = c.cls, val = c.text; int st = Style(c.h, -16);
      if (c.cls == "Static" && c.text == "") continue;
      if (c.cls == "Button") { int t = st & 15; int k = Ask(c.h, 0x00F0, 0, 0); if (t == 2 || t == 3 || t == 5 || t == 6) { kind = "Check"; val = k == 1 ? "on" : k == 2 ? "mixed" : "off"; } else if (t == 4 || t == 9) { kind = "Radio"; val = k == 1 ? "on" : "off"; } else if (t == 7) kind = "Group"; }
      if (c.cls == "ComboBox") { int n = Ask(c.h, 0x0146, 0, 0); var it = new List<string>(); for (int i = 0; i < n && i < 80; i++) it.Add(Get(c.h, 0x0148, i)); int cur = Ask(c.h, 0x0147, 0, 0); if (val == "" && cur >= 0 && cur < it.Count) val = it[cur]; val += "\t{" + string.Join(" | ", it.ToArray()) + "}"; }
      if (c.cls == "SysTabControl32") val = Ask(c.h, 0x1304, 0, 0) + " tabs, now " + Ask(c.h, 0x130B, 0, 0);
      s.Append(kind + "\t" + c.name + "\t" + val + "\t" + (c.r.l - w.l) + "," + (c.r.t - w.t) + " " + (c.r.r - c.r.l) + "x" + (c.r.b - c.r.t) + (IsWindowEnabled(c.h) ? "" : "\tdisabled") + "\r\n"); }
    return s.ToString(); }
  public static bool Shot(IntPtr h, string file) { RECT r; GetWindowRect(h, out r); int w = r.r - r.l, k = r.b - r.t; if (w < 1 || k < 1) return false;
    using (var b = new Bitmap(w, k)) { using (var g = Graphics.FromImage(b)) { IntPtr dc = g.GetHdc(); PrintWindow(h, dc, 2); g.ReleaseHdc(dc); } b.Save(file); } return true; }
  static void ClickAt(IntPtr h, int x, int y, bool twice) { IntPtr p = (IntPtr)((y << 16) | (x & 0xffff)); PostMessage(h, 0x0200, IntPtr.Zero, p); PostMessage(h, 0x0201, (IntPtr)1, p); PostMessage(h, 0x0202, IntPtr.Zero, p); if (twice) { PostMessage(h, 0x0203, (IntPtr)1, p); PostMessage(h, 0x0202, IntPtr.Zero, p); } }
  // One action on a dialog; the answer is empty when it was done. Everything is posted, so nothing waits for a dialog that it opens.
  public static string Act(IntPtr d, string verb, string arg) { string key = arg, val = ""; int e = arg.IndexOf('='); if (verb != "click" && verb != "mouse" && e >= 0) { key = arg.Substring(0, e); val = arg.Substring(e + 1); }
    if (verb == "cancel") { Cancel(d); return ""; } if (verb == "ok") { PostMessage(d, 0x0111, (IntPtr)1, IntPtr.Zero); return ""; } if (verb == "close") { Close(d); return ""; }
    if (verb == "mouse" || verb == "double") { var xy = arg.Split(','); RECT w; GetWindowRect(d, out w); int x = int.Parse(xy[0]) + w.l, y = int.Parse(xy[1]) + w.t; C hit = null; foreach (var c in Controls(d)) if (c.r.l <= x && x < c.r.r && c.r.t <= y && y < c.r.b && (hit == null || (c.r.r - c.r.l) * (c.r.b - c.r.t) <= (hit.r.r - hit.r.l) * (hit.r.b - hit.r.t))) hit = c;
      if (hit == null) return "nothing at " + arg; ClickAt(hit.h, x - hit.r.l, y - hit.r.t, verb == "double"); return ""; }
    int nth = 1; int at = key.LastIndexOf('#'); if (at > 0 && int.TryParse(key.Substring(at + 1), out nth)) key = key.Substring(0, at); else nth = 1;
    foreach (var c in Controls(d)) { if (verb == "tab" && c.cls == "SysTabControl32") { PostMessage(c.h, 0x1330, (IntPtr)int.Parse(arg), IntPtr.Zero); return ""; }
      if (c.name.Replace("&", "").Trim() != key.Trim() || c.cls == "Static") continue;
      if (verb == "click" && c.cls != "Button") continue; if (verb == "select" && c.cls != "ComboBox") continue; if (verb == "type" && c.cls != "Edit" && c.cls != "ComboBox") continue;
      if (--nth > 0) continue;
      if (verb == "click") { PostMessage(c.h, 0x00F5, IntPtr.Zero, IntPtr.Zero); return ""; }
      if (verb == "select") { int n = Ask(c.h, 0x0146, 0, 0); for (int i = 0; i < n; i++) if (Get(c.h, 0x0148, i) == val) { Ask(c.h, 0x014E, i, 0); PostMessage(GetParent(c.h), 0x0111, (IntPtr)((9 << 16) | (GetDlgCtrlID(c.h) & 0xffff)), c.h); PostMessage(GetParent(c.h), 0x0111, (IntPtr)((1 << 16) | (GetDlgCtrlID(c.h) & 0xffff)), c.h); return ""; } return "no item " + val; }
      if (verb == "type") { IntPtr r; SendMessageTimeout(c.h, 0x000C, IntPtr.Zero, new StringBuilder(val), 2, 1500, out r); PostMessage(c.h, 0x0101, (IntPtr)0x0D, IntPtr.Zero); PostMessage(GetParent(c.h), 0x0111, (IntPtr)((0x200 << 16) | (GetDlgCtrlID(c.h) & 0xffff)), c.h); return ""; } }
    return "no control '" + arg + "'"; }
  public static IntPtr MainWindow(uint pid) { IntPtr found = IntPtr.Zero; int best = 0; EnumWindows((h, l) => { uint q; GetWindowThreadProcessId(h, out q); RECT r; GetWindowRect(h, out r); int a = (r.r - r.l) * (r.b - r.t);
    if (q == pid && Class(h) != "#32770" && Text(h).StartsWith("Origin") && a > best) { best = a; found = h; } return true; }, IntPtr.Zero); return found; }
  public static void Command(uint pid, int id) { PostMessage(MainWindow(pid), 0x0111, (IntPtr)id, IntPtr.Zero); }
  public static void Close(IntPtr d) { PostMessage(d, 0x0010, IntPtr.Zero, IntPtr.Zero); }
}
"@
# The watchdog. A command that is refused often opens a window that waits for a click: when this worker's Origin shows
# a dialog and uses no processor time for 1.5 s, what the dialog says is kept (`#DIALOG` line) and it is cancelled, so
# the command returns. A command that has not returned in time for another reason costs the Origin.
$watch = [hashtable]::Synchronized(@{ deadline = [DateTime]::MaxValue; pid = 0; killed = $false; stop = $false; ui = $null; prefix = ''; said = [Collections.ArrayList]::Synchronized((New-Object Collections.ArrayList)) })
$dog = [powershell]::Create()
[void]$dog.AddScript({ param($w)
        $cpu = -1.0; $still = 0; $asked = 0
        while (-not $w.stop) {
            Start-Sleep -Milliseconds 250
            if ($w.pid) {
                $d = [PoolWin]::Dialog([uint32]$w.pid)
                if ($d -eq [IntPtr]::Zero) { $still = 0; $asked = 0 } elseif ($w.ui -and $w.ui.Count) {
                    # What the script asked for, one action at a time, each when Origin has come to rest.
                    $now = try { (Get-Process -Id $w.pid -ErrorAction Stop).TotalProcessorTime.TotalMilliseconds } catch { -1.0 }
                    if ($now - $cpu -lt 20) { $still++ } else { $still = 0 }
                    $cpu = $now
                    if ($still -ge 2) {
                        $a = [string]$w.ui[0]; $w.ui.RemoveAt(0); $still = 0
                        $verb, $arg = $a -split ':', 2
                        try {
                            switch ($verb) {
                                'dump' { [IO.File]::AppendAllText($w.prefix + '.txt', [PoolWin]::Dump($d)) }
                                'shot' { [void][PoolWin]::Shot($d, $w.prefix + $arg + '.png') }
                                'wait' { Start-Sleep -Milliseconds ([int]$arg) }
                                default { $e = [PoolWin]::Act($d, $verb, [string]$arg); if ($e) { [void]$w.said.Add("$a : $e") } }
                            }
                        } catch { [void]$w.said.Add("$a : $_") }
                    }
                } else {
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
        if ($c -eq '!') {
            $prefix, $acts = $l.Substring(1).Trim() -split '\|'
            $watch.prefix = $prefix.Trim().Replace('%WORK%', $job.work)
            if (-not $acts) { $acts = 'dump', 'shot:', 'cancel' }
            $watch.ui = [Collections.ArrayList]::Synchronized((New-Object Collections.ArrayList(, [string[]]$acts)))
            continue
        }
        if ($c -eq '@') {
            # "@SHOT file.png" photographs Origin's main window, "@CMD id" sends a menu command and waits for its dialogs.
            $verb, $arg = $l.Substring(1).Trim() -split ' ', 2
            if ($verb -eq 'SHOT') { $origin.Visible = 1; Start-Sleep -Milliseconds 400; [void][PoolWin]::Shot([PoolWin]::MainWindow([uint32]$watch.pid), $arg.Replace('%WORK%', $job.work)); $w.WriteLine("[SHOT] $arg") }
            elseif ($verb -eq 'CMD') {
                [PoolWin]::Command([uint32]$watch.pid, [int]$arg)
                $end = [DateTime]::UtcNow.AddSeconds(10); $quiet = 0
                while ([DateTime]::UtcNow -lt $end -and $quiet -lt 8) { Start-Sleep -Milliseconds 150; if ([PoolWin]::Dialog([uint32]$watch.pid) -ne [IntPtr]::Zero -or ($watch.ui -and $watch.ui.Count -and $quiet -lt 1 -and [DateTime]::UtcNow -lt $end.AddSeconds(-6))) { $quiet = 0 } else { $quiet++ } }
                $w.WriteLine("[CMD] $arg")
            }
            while ($watch.said.Count) { $w.WriteLine("#DIALOG $($watch.said[0])"); $watch.said.RemoveAt(0) }
            $watch.ui = $null; continue
        }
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
            if ($watch.ui -and $watch.ui.Count) { $w.WriteLine("#UI not done: $($watch.ui -join ' | ')") }
            $watch.ui = $null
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
