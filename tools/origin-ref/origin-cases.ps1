param(
    # Case files to run (default: every file in cases\). Names without a folder are looked up in cases\.
    [string[]]$Cases = @(),
    # Seconds one Origin command may take before the watchdog closes Origin (the run then resumes after that case).
    [int]$TimeoutSec = 60,
    # Skip Origin and only re-parse the last raw output and run the test (for working on case tolerances).
    [switch]$NoOrigin,
    # Skip the cargo test at the end.
    [switch]$NoTest,
    # Cases per script when the Origin pool is up (origin-pool.ps1 start); the pool runs several scripts at once.
    [int]$ShardSize = 60
)
# Data-driven Origin comparisons in one command: case files -> lines script -> Origin (one session for all
# cases) -> JSON fixtures in crates/<crate>/tests/data/origin -> cargo test --test it origin_cases in each crate
# the case files name (`"crate"`, default calc).
# See README.md, "Data-driven comparisons". Needs Origin only when -NoOrigin is not given.
$ErrorActionPreference = 'Stop'
$here = $PSScriptRoot
$repo = (Resolve-Path (Join-Path $here '..\..')).Path
$runDir = Join-Path $here 'cases\.run'
New-Item -ItemType Directory -Force $runDir | Out-Null
$fixtures = Join-Path $repo 'crates\{crate}\tests\data\origin'
if ($Cases.Count -eq 0) { $Cases = @(Get-ChildItem (Join-Path $here 'cases') -Filter *.json | ForEach-Object FullName) }
$Cases = @($Cases | ForEach-Object { if (Test-Path $_) { (Resolve-Path $_).Path } else { Join-Path $here "cases\$_" } })
$py = @('-I', (Join-Path $here 'origin_cases.py'))

$sw = [Diagnostics.Stopwatch]::StartNew()
if (-not $NoOrigin) {
    Get-ChildItem $runDir -Include 'raw*.out', 'pass*.lines.txt', 'pass*.out' -Recurse -ErrorAction SilentlyContinue | Remove-Item
    $pool = (& (Join-Path $here 'origin-pool.ps1') status | Select-Object -First 1) -notmatch ' 0$'
    $exclude = @()
    for ($pass = 1; $pass -le 10; $pass++) {
        $script = Join-Path $runDir "pass$pass.lines.txt"; $map = Join-Path $runDir "pass$pass.map.json"
        $genArgs = $py + @('gen')
        if ($exclude.Count) { $ex = Join-Path $runDir "exclude$pass.json"; ConvertTo-Json @($exclude) | Set-Content $ex -Encoding ascii; $genArgs += @('--exclude', $ex) }
        if ($pool) { $genArgs += @('--shard', $ShardSize) }
        & python @genArgs $script $map @Cases
        if ($LASTEXITCODE) { throw 'generator failed' }
        $t0 = $sw.Elapsed.TotalSeconds
        if ($pool) {
            Get-ChildItem $runDir -Filter "raw$pass.*.out" -ErrorAction SilentlyContinue | Remove-Item
            $shards = @(Get-ChildItem $runDir -Filter "pass$pass.*.lines.txt" | ForEach-Object FullName)
            & (Join-Path $here 'origin-pool.ps1') run -Script $shards -OutDir $runDir -WorkDir $here -TimeoutSec $TimeoutSec
            $raws = @(Get-ChildItem $runDir -Filter "pass$pass.*.out" | ForEach-Object { $to = $_.FullName -replace 'pass(\d+\.\d+)\.out$', 'raw$1.out'; Move-Item $_.FullName $to -Force; $to })
        } else {
            $raws = @(Join-Path $runDir "raw$pass.out")
            & (Join-Path $here 'run-labtalk-safe.ps1') -Script $script -WorkDir $here -TimeoutSec $TimeoutSec -NoPool | Set-Content $raws[0] -Encoding utf8
        }
        "Origin pass {0}: {1:N1} s" -f $pass, ($sw.Elapsed.TotalSeconds - $t0)
        & python @py parse $map @raws --out-dir $fixtures
        if ($LASTEXITCODE) { throw 'parser failed' }
        # Cases the watchdog cut off are run again in a fresh Origin, without the case that hung.
        # Assigned first: in PowerShell 5.1 an inline @(... | ConvertFrom-Json) turns [] into one item.
        $parsed = Get-Content (Join-Path $runDir "not_run.json") -Raw | ConvertFrom-Json
        $notRun = @($parsed | Where-Object { $_ })
        if ($notRun.Count -eq 0) { break }
        $all = (Get-Content $map -Raw | ConvertFrom-Json).suites | ForEach-Object { $s = $_.suite; $_.cases | ForEach-Object { "$s/$($_.id)" } }
        $exclude = @($all | Where-Object { $notRun -notcontains $_ })
        "{0} cases not run (Origin closed); running them again" -f $notRun.Count
    }
} else {
    # The map is made again from the case files, so edits to tolerances, known disagreements and notes are picked up.
    $map = Join-Path $runDir 'noorigin.map.json'
    & python @py gen (Join-Path $runDir 'noorigin.lines.txt') $map @Cases
    $raws = @(Get-ChildItem $runDir -Filter 'raw*.out' | Sort-Object { [int]($_.BaseName -replace '^raw(\d+).*$', '$1') }, Name | ForEach-Object FullName)
    & python @py parse $map @raws --out-dir $fixtures --keep-previous
    if ($LASTEXITCODE) { throw 'parser failed' }
}
"Origin and parsing: {0:N1} s" -f $sw.Elapsed.TotalSeconds
if (-not $NoTest) {
    Push-Location $repo
    $ErrorActionPreference = 'Continue'   # cargo writes its progress to stderr
    # One test per crate the chosen case files name.
    $crates = @($Cases | ForEach-Object { $c = (Get-Content $_ -Raw | ConvertFrom-Json).crate; if ($c) { $c } else { 'calc' } } | Sort-Object -Unique)
    $failed = 0
    try {
        foreach ($c in $crates) {
            cargo test -p "argos-$c" --test it origin_cases -- --nocapture
            if ($LASTEXITCODE) { $failed = $LASTEXITCODE }
        }
    } finally { Pop-Location }
    "Total: {0:N1} s" -f $sw.Elapsed.TotalSeconds
    exit $failed
}
