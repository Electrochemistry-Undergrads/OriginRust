<#
.SYNOPSIS
  Argos installer, updater and uninstaller for Windows 10/11 (Windows PowerShell 5.1).

.DESCRIPTION
  Argos is built on this computer from its Git repository. This script:
    - installs what is missing (Git, Visual Studio C++ Build Tools, Rust), after asking;
    - clones or updates the source in HOME\source and builds it with cargo;
    - installs the programs into HOME\bin (safe while Argos is running);
    - creates the Start menu entries, the PATH entry, the .argos file association and the
      entry in Settings > Apps.
  HOME is %LOCALAPPDATA%\Programs\Argos unless -InstallDir or the ARGOS_HOME variable says otherwise.
  See installer\README.md for the full contract (folders, files, flags, the two stages).

  Usage (from a ZIP or a clone):
    powershell -ExecutionPolicy Bypass -File installer\install.ps1          install or repair
    install.ps1 -Update                 update now (no launch)
    install.ps1 -Update -Background     what the launcher runs: no questions, log to logs\update.log
    install.ps1 -Uninstall              remove Argos (keeps Argos's own data, Git, Rust, Build Tools)
    install.ps1 -Status                 show what is installed
    install.ps1 -AutoUpdate on|off      save the setting
    install.ps1 -Branch NAME            follow another branch (saved)
    install.ps1 -Repo URL               use another repository URL
    Other switches: -Force -Yes -NoLaunch -NoPath -NoDesktopShortcut -PauseAtEnd -InstallDir DIR

  Two stages: stage 1 (any copy of this script) takes the lock, gets the newest source and then
  runs stage 2 (-Stage2, internal) from that fresh source, so the newest installer always does
  the build and the integration.
#>
[CmdletBinding()]
param(
    [switch]$Update,
    [switch]$Background,
    [switch]$Uninstall,
    [switch]$Status,
    [string]$Branch,
    [string]$Repo,
    [ValidateSet('on', 'off')]
    [string]$AutoUpdate,
    [switch]$Force,
    [switch]$Yes,
    [switch]$NoLaunch,
    [switch]$NoPath,
    [switch]$NoDesktopShortcut,
    [switch]$PauseAtEnd,
    [string]$InstallDir,
    [switch]$Stage2
)

Set-StrictMode -Version 2
$ErrorActionPreference = 'Stop'

# Keep the script-level bound parameters: inside functions $PSBoundParameters means something else.
$script:Bound = $PSBoundParameters

if ($env:OS -ne 'Windows_NT') {
    Write-Host 'This installer is for Windows. On macOS and Linux run: bash installer/install.sh' -ForegroundColor Red
    exit 1
}

# ---------------------------------------------------------------------------------------------
# Constants and script-wide state
# ---------------------------------------------------------------------------------------------
$script:DefaultRepo = 'https://github.com/Electrochemistry-Undergrads/OriginRust.git'
$script:DefaultBranch = 'main'
$script:Packages = @('argos-app', 'argos-cli', 'argos-mcp', 'argos-launcher')
$script:Binaries = @('argos-app.exe', 'argos.exe', 'argos-mcp.exe', 'argos-launcher.exe')
$script:ArgosHome = $null
$script:LogFile = $null
$script:HaveLock = $false
$script:Confirmed = $false
$script:ExitCode = 0
$script:CurBranch = $null
$script:Git = $null
$script:PowerShellExe = Join-Path $env:SystemRoot 'System32\WindowsPowerShell\v1.0\powershell.exe'

# ---------------------------------------------------------------------------------------------
# Logging: interactive -> console; background -> logs\update.log with a timestamp.
# ---------------------------------------------------------------------------------------------
function Write-Log {
    param([string]$Text, [string]$Color = 'Gray')
    if ($Background) {
        if ($script:LogFile) {
            try {
                $stamp = Get-Date -Format 'yyyy-MM-dd HH:mm:ss'
                Add-Content -LiteralPath $script:LogFile -Value ($stamp + ' ' + $Text)
            } catch { }
        }
    } else {
        Write-Host $Text -ForegroundColor $Color
    }
}
function Write-Step { param([string]$Text) Write-Log ('==> ' + $Text) 'Cyan' }
function Write-Info { param([string]$Text) Write-Log $Text 'Gray' }
function Write-Warn { param([string]$Text) Write-Log ('Warning: ' + $Text) 'Yellow' }
function Write-Fail { param([string]$Text) Write-Log ('ERROR: ' + $Text) 'Red' }

# ---------------------------------------------------------------------------------------------
# Small file helpers
# ---------------------------------------------------------------------------------------------
function Write-Text {
    # Write a UTF-8 file without BOM (the launcher reads these files too).
    param([string]$Path, [string]$Text)
    [System.IO.File]::WriteAllText($Path, $Text, (New-Object System.Text.UTF8Encoding($false)))
}

function Read-Text {
    # Trimmed content of a small text file, or '' if missing/empty.
    param([string]$Path)
    if (-not (Test-Path -LiteralPath $Path)) { return '' }
    $t = Get-Content -LiteralPath $Path -Raw -ErrorAction SilentlyContinue
    if ($null -eq $t) { return '' }
    return $t.Trim()
}

function Read-KeyValueFile {
    # key=value lines; blank lines and # comments ignored; split on the first '='; keys ignore case.
    # -StripComments also drops a '#' comment after the value (settings.conf, as the launcher reads it;
    # not installed.txt, whose commit subject may contain '#').
    param([string]$Path, [switch]$StripComments)
    $result = New-Object System.Collections.Hashtable ([StringComparer]::OrdinalIgnoreCase)
    if (Test-Path -LiteralPath $Path) {
        foreach ($line in @(Get-Content -LiteralPath $Path)) {
            $t = ("$line").Trim()
            if ($StripComments) { $t = ($t -split '#', 2)[0].Trim() }
            if ($t.Length -eq 0 -or $t.StartsWith('#')) { continue }
            $i = $t.IndexOf('=')
            if ($i -lt 1) { continue }
            $result[$t.Substring(0, $i).Trim()] = $t.Substring($i + 1).Trim()
        }
    }
    return $result
}

function Get-Value {
    param($Table, [string]$Key, [string]$Default = '')
    if ($Table.ContainsKey($Key) -and $Table[$Key]) { return [string]$Table[$Key] }
    return $Default
}

function Resolve-AbsolutePath {
    param([string]$Path)
    $full = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Path)
    if ($full.Length -gt 3) { $full = $full.TrimEnd('\') }
    return $full
}

function Get-ShortCommit {
    param([string]$Commit)
    if (-not $Commit) { return '' }
    return $Commit.Substring(0, [Math]::Min(7, $Commit.Length))
}

# ---------------------------------------------------------------------------------------------
# Running native programs.
# With $ErrorActionPreference = 'Stop', PS 5.1 turns redirected stderr lines into terminating
# errors, so these helpers switch to 'Continue' while a native program runs.
# ---------------------------------------------------------------------------------------------
function Invoke-Tool {
    # Run a program, interactive: live on the console; background: appended to the log.
    # Returns the exit code.
    param([string]$Exe, [string[]]$Arguments)
    $old = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    $global:LASTEXITCODE = 0
    try {
        if ($Background) {
            & $Exe @Arguments 2>&1 | ForEach-Object { "$_" } | Add-Content -LiteralPath $script:LogFile
        } else {
            & $Exe @Arguments | Out-Host
        }
        $code = $LASTEXITCODE
    } finally {
        $ErrorActionPreference = $old
    }
    return [int]$code
}

function Invoke-ToolCapture {
    # Run a program and return its standard output as trimmed text ('' on failure).
    param([string]$Exe, [string[]]$Arguments)
    $old = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    $global:LASTEXITCODE = 0
    try {
        $out = & $Exe @Arguments 2>$null
        $code = $LASTEXITCODE
    } finally {
        $ErrorActionPreference = $old
    }
    if ($code -ne 0) { return '' }
    return (($out | Out-String).Trim())
}

# ---------------------------------------------------------------------------------------------
# Folders, settings
# ---------------------------------------------------------------------------------------------
function Resolve-ArgosHome {
    # The launcher runs HOME\install.ps1 without -InstallDir, so a copy that sits in an install folder
    # uses that folder.
    $own = $PSScriptRoot
    $ownIsHome = ($own -and (Test-Path -LiteralPath (Join-Path $own 'state')) -and (Test-Path -LiteralPath (Join-Path $own 'source')))
    if ($InstallDir) {
        $h = $InstallDir
    } elseif ($env:ARGOS_HOME) {
        $h = $env:ARGOS_HOME
    } elseif ($ownIsHome) {
        $h = $own
    } else {
        $h = Join-Path $env:LOCALAPPDATA 'Programs\Argos'
    }
    return (Resolve-AbsolutePath $h)
}

function Test-IsDefaultHome {
    $default = Resolve-AbsolutePath (Join-Path $env:LOCALAPPDATA 'Programs\Argos')
    return ($script:ArgosHome -ieq $default)
}

function Initialize-Home {
    # Resolve HOME, create its folders, set up the log and the no-prompt Git environment.
    $script:ArgosHome = Resolve-ArgosHome
    foreach ($d in @($script:ArgosHome, (Join-Path $script:ArgosHome 'state'), (Join-Path $script:ArgosHome 'logs'))) {
        if (-not (Test-Path -LiteralPath $d)) { New-Item -ItemType Directory -Path $d -Force | Out-Null }
    }
    $script:LogFile = Join-Path (Join-Path $script:ArgosHome 'logs') 'update.log'
    if ($Background) {
        # Keep the log small: above 1 MB keep only the last 2000 lines.
        try {
            if (Test-Path -LiteralPath $script:LogFile) {
                if ((Get-Item -LiteralPath $script:LogFile).Length -gt 1MB) {
                    $tail = @(Get-Content -LiteralPath $script:LogFile -Tail 2000)
                    Set-Content -LiteralPath $script:LogFile -Value $tail
                }
            }
        } catch { }
        # Background Git must never wait for a password or a question.
        $env:GIT_TERMINAL_PROMPT = '0'
        $env:GCM_INTERACTIVE = 'never'
        if (-not $env:GIT_SSH_COMMAND) { $env:GIT_SSH_COMMAND = 'ssh -o BatchMode=yes' }
    }
}

function Get-SettingsPath { return (Join-Path $script:ArgosHome 'settings.conf') }
function Get-StatePath { param([string]$Name) return (Join-Path (Join-Path $script:ArgosHome 'state') $Name) }
function Get-SourceDir { return (Join-Path $script:ArgosHome 'source') }
function Get-BinDir { return (Join-Path $script:ArgosHome 'bin') }

function Initialize-Settings {
    # Written once with the defaults, then left to the user.
    $file = Get-SettingsPath
    if (Test-Path -LiteralPath $file) { return }
    $lines = @(
        '# Check for updates when Argos starts: on or off.',
        'auto_update = on',
        '# Hours between update checks; 0 checks at every start.',
        'check_hours = 1',
        '# The branch of the repository to follow.',
        'branch = main'
    )
    [System.IO.File]::WriteAllLines($file, [string[]]$lines, (New-Object System.Text.UTF8Encoding($false)))
}

function Set-SettingValue {
    # Replace the "key = value" line in place, or append it.
    param([string]$Key, [string]$Value)
    $file = Get-SettingsPath
    $lines = @()
    if (Test-Path -LiteralPath $file) { $lines = @(Get-Content -LiteralPath $file) }
    $out = New-Object System.Collections.ArrayList
    $found = $false
    $pattern = '^\s*' + [regex]::Escape($Key) + '\s*='
    foreach ($l in $lines) {
        if ((-not $found) -and ("$l" -match $pattern)) {
            [void]$out.Add($Key + ' = ' + $Value)
            $found = $true
        } else {
            [void]$out.Add("$l")
        }
    }
    if (-not $found) { [void]$out.Add($Key + ' = ' + $Value) }
    [System.IO.File]::WriteAllLines($file, [string[]]@($out), (New-Object System.Text.UTF8Encoding($false)))
}

function Resolve-Branch {
    # -Branch (saved), else settings.conf, else main.
    if ($script:Bound.ContainsKey('Branch') -and $Branch) { return $Branch }
    $s = Read-KeyValueFile (Get-SettingsPath) -StripComments
    return (Get-Value $s 'branch' $script:DefaultBranch)
}

# ---------------------------------------------------------------------------------------------
# Lock: HOME\update.lock is a directory (creating it is atomic) holding the owner's pid.
# ---------------------------------------------------------------------------------------------
function Test-LockStale {
    param([string]$Lock)
    $item = Get-Item -LiteralPath $Lock -ErrorAction SilentlyContinue
    if (-not $item) { return $false }
    if (((Get-Date) - $item.LastWriteTime).TotalHours -gt 6) { return $true }
    $pidFile = Join-Path $Lock 'pid'
    if (Test-Path -LiteralPath $pidFile) {
        $id = 0
        if ([int]::TryParse((Read-Text $pidFile), [ref]$id)) {
            if ($id -le 0) { return $true }
            $p = Get-Process -Id $id -ErrorAction SilentlyContinue
            if (-not $p) { return $true }
        }
    } elseif (((Get-Date) - $item.LastWriteTime).TotalMinutes -gt 1) {
        # No pid after a minute: the owner died right after creating the lock.
        return $true
    }
    return $false
}

function Enter-Lock {
    # Returns $true when the lock is ours, $false in background mode when someone else holds it.
    $lock = Join-Path $script:ArgosHome 'update.lock'
    $deadline = (Get-Date).AddMinutes(30)
    $announced = $false
    while ($true) {
        $created = $false
        try {
            New-Item -ItemType Directory -Path $lock -ErrorAction Stop | Out-Null
            $created = $true
        } catch {
            if (-not (Test-Path -LiteralPath $lock)) { throw }
        }
        if ($created) {
            $script:HaveLock = $true
            try { Write-Text (Join-Path $lock 'pid') ([string]$PID) } catch { }
            return $true
        }
        if (Test-LockStale $lock) {
            Remove-Item -LiteralPath $lock -Recurse -Force -ErrorAction SilentlyContinue
            if (-not (Test-Path -LiteralPath $lock)) { continue }
        }
        if ($Background) { return $false }
        if (-not $announced) {
            Write-Info 'Another install or update is running; waiting...'
            $announced = $true
        }
        if ((Get-Date) -gt $deadline) {
            throw 'Gave up waiting for the other install or update after 30 minutes.'
        }
        Start-Sleep -Seconds 5
    }
}

function Exit-Lock {
    if ($script:HaveLock -and $script:ArgosHome) {
        $lock = Join-Path $script:ArgosHome 'update.lock'
        Remove-Item -LiteralPath $lock -Recurse -Force -ErrorAction SilentlyContinue
        $script:HaveLock = $false
    }
}

# ---------------------------------------------------------------------------------------------
# Prerequisite detection
# ---------------------------------------------------------------------------------------------
function Find-Git {
    $cmd = Get-Command git -ErrorAction SilentlyContinue
    if ($cmd) { return $cmd.Source }
    $p = Join-Path $env:ProgramFiles 'Git\cmd\git.exe'
    if (Test-Path -LiteralPath $p) { return $p }
    return $null
}

function Get-CargoBin {
    $ch = $env:CARGO_HOME
    if (-not $ch) { $ch = Join-Path $env:USERPROFILE '.cargo' }
    return (Join-Path $ch 'bin')
}

function Find-Cargo {
    $cmd = Get-Command cargo -ErrorAction SilentlyContinue
    if ($cmd) { return $cmd.Source }
    $p = Join-Path (Get-CargoBin) 'cargo.exe'
    if (Test-Path -LiteralPath $p) { return $p }
    return $null
}

function Find-CargoTool {
    # rustc.exe or rustup.exe: next to cargo, else on PATH, else $null.
    param([string]$Name)
    $cargo = Find-Cargo
    if ($cargo) {
        $p = Join-Path (Split-Path -Parent $cargo) ($Name + '.exe')
        if (Test-Path -LiteralPath $p) { return $p }
    }
    $cmd = Get-Command $Name -ErrorAction SilentlyContinue
    if ($cmd) { return $cmd.Source }
    return $null
}

function Test-IsArm64 {
    return (($env:PROCESSOR_ARCHITECTURE -eq 'ARM64') -or ($env:PROCESSOR_ARCHITEW6432 -eq 'ARM64'))
}

function Get-ProgramFilesX86 {
    $p = ${env:ProgramFiles(x86)}
    if (-not $p) { $p = $env:ProgramFiles }
    return $p
}

function Get-VsWhere {
    $p = Join-Path (Get-ProgramFilesX86) 'Microsoft Visual Studio\Installer\vswhere.exe'
    if (Test-Path -LiteralPath $p) { return $p }
    return $null
}

function Get-VcComponent {
    if (Test-IsArm64) { return 'Microsoft.VisualStudio.Component.VC.Tools.ARM64' }
    return 'Microsoft.VisualStudio.Component.VC.Tools.x86.x64'
}

function Test-Msvc {
    $vswhere = Get-VsWhere
    if (-not $vswhere) { return $false }
    $out = Invoke-ToolCapture $vswhere @('-latest', '-products', '*', '-requires', (Get-VcComponent), '-property', 'installationPath')
    return [bool]$out
}

function Test-WinSdk {
    # build.rs of the app embeds the icon with the Windows SDK resource compiler rc.exe.
    $arch = 'x64'
    if (Test-IsArm64) { $arch = 'arm64' }
    $bin = Join-Path (Get-ProgramFilesX86) 'Windows Kits\10\bin'
    if (-not (Test-Path -LiteralPath $bin)) { return $false }
    foreach ($d in @(Get-ChildItem -LiteralPath $bin -Directory -Filter '10.*' -ErrorAction SilentlyContinue)) {
        if (Test-Path -LiteralPath (Join-Path (Join-Path $d.FullName $arch) 'rc.exe')) { return $true }
    }
    return $false
}

function Get-MissingPrereqs {
    # Names of what is missing: git, buildtools, rust. GitOnly checks Git alone.
    param([bool]$GitOnly)
    $m = @()
    if (-not (Find-Git)) { $m += 'git' }
    if (-not $GitOnly) {
        if (-not ((Test-Msvc) -and (Test-WinSdk))) { $m += 'buildtools' }
        if (-not (Find-Cargo)) { $m += 'rust' }
    }
    return $m
}

# ---------------------------------------------------------------------------------------------
# Prerequisite installation (interactive only)
# ---------------------------------------------------------------------------------------------
function Test-PathContains {
    param([string]$List, [string]$Dir)
    $want = $Dir.TrimEnd('\').ToLowerInvariant()
    foreach ($e in ($List -split ';')) {
        if ($e.Trim().TrimEnd('\').ToLowerInvariant() -eq $want) { return $true }
    }
    return $false
}

function Update-SessionPath {
    # After an install, pick up the new PATH entries without restarting the shell.
    $m = [Environment]::GetEnvironmentVariable('Path', 'Machine')
    $u = [Environment]::GetEnvironmentVariable('Path', 'User')
    $env:Path = ('{0};{1}' -f $m, $u).Trim(';')
    $cb = Get-CargoBin
    if (-not (Test-PathContains $env:Path $cb)) { $env:Path = $env:Path + ';' + $cb }
}

function Find-Winget {
    $cmd = Get-Command winget -ErrorAction SilentlyContinue
    if ($cmd) { return $cmd.Source }
    return $null
}

function Stop-NoWinget {
    Write-Fail 'The Windows Package Manager (winget) is not available, so Argos cannot install the tools for you.'
    Write-Info 'Install these by hand, then run this installer again:'
    Write-Info '  Git: https://git-scm.com/download/win'
    Write-Info '  Visual Studio C++ Build Tools: https://visualstudio.microsoft.com/visual-cpp-build-tools/'
    Write-Info '    (choose the "Desktop development with C++" workload)'
    throw 'winget is missing.'
}

function Install-GitTool {
    $winget = Find-Winget
    if (-not $winget) { Stop-NoWinget }
    Write-Step 'Installing Git (Windows may ask for administrator permission)'
    [void](Invoke-Tool $winget @('install', '--id', 'Git.Git', '--exact', '--source', 'winget', '--accept-package-agreements', '--accept-source-agreements'))
    Update-SessionPath
    if (-not (Find-Git)) {
        throw 'Git was installed but cannot be found yet. Close this window and run the installer again.'
    }
}

function Install-BuildTools {
    $winget = Find-Winget
    $vswhere = Get-VsWhere
    $instPath = ''
    $productId = ''
    if ($vswhere) {
        $instPath = ((Invoke-ToolCapture $vswhere @('-latest', '-products', '*', '-property', 'installationPath')) -split "`r?`n")[0]
        $productId = ((Invoke-ToolCapture $vswhere @('-latest', '-products', '*', '-property', 'productId')) -split "`r?`n")[0]
    }
    if ($instPath) {
        # A Visual Studio exists but lacks the C++ tools or the SDK: add the workload to it.
        $setup = Join-Path (Get-ProgramFilesX86) 'Microsoft Visual Studio\Installer\setup.exe'
        $workload = 'Microsoft.VisualStudio.Workload.NativeDesktop'
        if ($productId -eq 'Microsoft.VisualStudio.Product.BuildTools') { $workload = 'Microsoft.VisualStudio.Workload.VCTools' }
        Write-Step 'Adding the C++ tools to Visual Studio (this can take 5 to 20 minutes)'
        $argText = 'modify --installPath "' + $instPath + '" --add ' + $workload + ' --includeRecommended --passive --norestart'
        $proc = Start-Process -FilePath $setup -ArgumentList $argText -Verb RunAs -Wait -PassThru
        Write-Info ('Visual Studio Installer finished with code ' + $proc.ExitCode + '.')
    } else {
        if (-not $winget) { Stop-NoWinget }
        Write-Step 'Installing the Visual Studio C++ Build Tools (several GB, 5 to 20 minutes)'
        $override = '--passive --wait --norestart --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended'
        [void](Invoke-Tool $winget @('install', '--id', 'Microsoft.VisualStudio.2022.BuildTools', '--exact', '--source', 'winget', '--accept-package-agreements', '--accept-source-agreements', '--override', $override))
    }
    Update-SessionPath
    if (-not (Test-Msvc)) { throw 'The C++ build tools are still missing after the installation. Install the "Desktop development with C++" workload from the Visual Studio Installer and run this installer again.' }
    if (-not (Test-WinSdk)) { throw 'The Windows SDK is still missing after the installation. Add "Windows 10/11 SDK" in the Visual Studio Installer and run this installer again.' }
}

function Install-RustTool {
    Write-Step 'Installing Rust'
    try {
        [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
    } catch { }
    $arch = 'x86_64'
    if (Test-IsArm64) { $arch = 'aarch64' }
    $url = 'https://static.rust-lang.org/rustup/dist/' + $arch + '-pc-windows-msvc/rustup-init.exe'
    $tmp = Join-Path $env:TEMP 'rustup-init.exe'
    try {
        Invoke-WebRequest -UseBasicParsing -Uri $url -OutFile $tmp
        $code = Invoke-Tool $tmp @('-y', '--profile', 'minimal', '--default-toolchain', 'stable')
        if ($code -ne 0) { throw ('rustup-init failed with code ' + $code + '.') }
    } finally {
        Remove-Item -LiteralPath $tmp -Force -ErrorAction SilentlyContinue
    }
    Update-SessionPath
    if (-not (Find-Cargo)) { throw 'Rust was installed but cargo cannot be found. Close this window and run the installer again.' }
}

function Confirm-Yes {
    param([string]$Question)
    if ($Yes) { return $true }
    $a = Read-Host ($Question + ' [Y/n]')
    return ($a -eq '' -or $a -match '^[Yy]')
}

function Assert-Prerequisites {
    # Both stages check everything (stage 2 again, after a push may have changed the needs). Background
    # never installs anything.
    param([bool]$GitOnly)
    $missing = @(Get-MissingPrereqs $GitOnly)
    if ($missing.Count -eq 0) { return }

    if ($Background) {
        throw ('Missing: ' + ($missing -join ', ') + '. Run "Update Argos" from the Start menu to install it.')
    }

    Write-Step 'Argos needs some tools that this computer does not have yet'
    if ($missing -contains 'git') { Write-Info '  - Git (about 300 MB; downloads the Argos source)' }
    if ($missing -contains 'buildtools') { Write-Info '  - Visual Studio C++ Build Tools and Windows SDK (several GB, 5 to 20 minutes, needs administrator permission)' }
    if ($missing -contains 'rust') { Write-Info '  - Rust (about 500 MB)' }
    if (-not (Confirm-Yes 'Install them now?')) {
        throw 'Cancelled: the tools are needed to build Argos.'
    }
    # Stage 2 checks again; it must not ask a second time.
    $script:Confirmed = $true

    # Order matters: Rust last, so that rustup-init finds the C++ tools and does not ask questions.
    if ($missing -contains 'git') { Install-GitTool }
    if ($missing -contains 'buildtools') { Install-BuildTools }
    if ($missing -contains 'rust') { Install-RustTool }

    $still = @(Get-MissingPrereqs $GitOnly)
    if ($still.Count -gt 0) { throw ('Still missing after installing: ' + ($still -join ', ') + '.') }
}

function Assert-RustVersion {
    # The workspace says which Rust it needs (rust-version); update stable when ours is older.
    $toml = Join-Path (Get-SourceDir) 'Cargo.toml'
    if (-not (Test-Path -LiteralPath $toml)) { return }
    $text = Get-Content -LiteralPath $toml -Raw
    if ($text -notmatch '(?m)^\s*rust-version\s*=\s*"([0-9.]+)"') { return }
    $required = [version]$Matches[1]

    $getCurrent = {
        $rustc = Find-CargoTool 'rustc'
        if (-not $rustc) { return $null }
        $v = Invoke-ToolCapture $rustc @('--version')
        if ($v -match 'rustc (\d+\.\d+\.\d+)') { return [version]$Matches[1] }
        return $null
    }
    $current = & $getCurrent
    if ($current -and ($current -ge $required)) { return }

    $rustup = Find-CargoTool 'rustup'
    if ($rustup) {
        Write-Step ('Updating Rust (Argos needs ' + $required + ' or newer)')
        [void](Invoke-Tool $rustup @('update', 'stable'))
        $current = & $getCurrent
        if ($current -and ($current -ge $required)) { return }
    }
    throw ('Argos needs Rust ' + $required + ' or newer, and updating it did not work. Run "rustup update stable" in a terminal.')
}

# ---------------------------------------------------------------------------------------------
# Stage 1: lock, Git, source checkout, hand over to stage 2 from the fresh checkout
# ---------------------------------------------------------------------------------------------
function Test-AllBinaries {
    $bin = Get-BinDir
    foreach ($b in $script:Binaries) {
        if (-not (Test-Path -LiteralPath (Join-Path $bin $b))) { return $false }
    }
    return $true
}

function Update-LastCheck {
    $f = Get-StatePath 'last-check'
    if (Test-Path -LiteralPath $f) {
        (Get-Item -LiteralPath $f).LastWriteTime = Get-Date
    } else {
        New-Item -ItemType File -Path $f -Force | Out-Null
    }
}

function Invoke-Git {
    # Run git with a directory; returns the exit code.
    param([string[]]$GitArguments)
    return (Invoke-Tool $script:Git $GitArguments)
}

function Get-HeadCommit {
    $c = Invoke-ToolCapture $script:Git @('-C', (Get-SourceDir), 'rev-parse', 'HEAD')
    return $c.Trim()
}

function Invoke-Stage1 {
    Initialize-Home
    Initialize-Settings
    $installedFile = Get-StatePath 'installed.txt'

    if ($script:Bound.ContainsKey('Branch') -and $Branch) { Set-SettingValue 'branch' $Branch }
    if ($script:Bound.ContainsKey('AutoUpdate') -and $AutoUpdate) { Set-SettingValue 'auto_update' $AutoUpdate }

    # -AutoUpdate alone, with Argos installed: only save the setting.
    if ($script:Bound.ContainsKey('AutoUpdate') -and (Test-Path -LiteralPath $installedFile)) {
        $ignore = @('AutoUpdate', 'InstallDir', 'PauseAtEnd', 'Yes', 'Verbose')
        $others = @($script:Bound.Keys | Where-Object { $ignore -notcontains $_ })
        if ($others.Count -eq 0) {
            Write-Info ('Automatic updates are now ' + $AutoUpdate + '.')
            return
        }
    }

    if ($Background) { Write-Step 'Background update started' }

    if (-not (Enter-Lock)) {
        Write-Info 'Another install or update holds the lock; nothing to do.'
        $script:ExitCode = 0
        return
    }
    Update-LastCheck

    # All prerequisites are checked here, so a new computer gets one question for everything.
    Assert-Prerequisites $false
    $script:Git = Find-Git
    if (-not $script:Git) { throw 'Git was not found.' }

    $script:CurBranch = Resolve-Branch
    $repoUrl = $script:DefaultRepo
    if ($Repo) { $repoUrl = $Repo }
    $source = Get-SourceDir

    if (-not (Test-Path -LiteralPath (Join-Path $source '.git'))) {
        if (Test-Path -LiteralPath $source) {
            $broken = $source + '.broken-' + (Get-Date -Format 'yyyyMMdd-HHmmss')
            Write-Warn ('The source folder is not a Git clone; moving it to ' + $broken)
            Move-Item -LiteralPath $source -Destination $broken
        }
        Write-Step ('Downloading the Argos source (' + $script:CurBranch + ')')
        Write-Info 'Git may ask you to sign in to GitHub: use the account that can open the repository.'
        $code = Invoke-Git @('clone', '--depth', '1', '--branch', $script:CurBranch, $repoUrl, $source)
        if ($code -ne 0) { throw ('git clone failed (exit code ' + $code + ').') }
    } else {
        Write-Step ('Checking GitHub for new commits (' + $script:CurBranch + ')')
        if ($Repo) {
            $code = Invoke-Git @('-C', $source, 'remote', 'set-url', 'origin', $Repo)
            if ($code -ne 0) { throw ('git remote set-url failed (exit code ' + $code + ').') }
        }
        $code = Invoke-Git @('-C', $source, 'fetch', '--depth', '1', 'origin', $script:CurBranch)
        if ($code -ne 0) { throw ('git fetch failed (exit code ' + $code + '). Run "Update Argos" from the Start menu to sign in again.') }
        $code = Invoke-Git @('-C', $source, 'checkout', '--force', '-B', $script:CurBranch, 'FETCH_HEAD')
        if ($code -ne 0) { throw ('git checkout failed (exit code ' + $code + ').') }
        $code = Invoke-Git @('-C', $source, 'clean', '-fdq')
        if ($code -ne 0) { throw ('git clean failed (exit code ' + $code + ').') }
    }

    $new = Get-HeadCommit
    if (-not $new) { throw 'Could not read the commit of the downloaded source.' }

    if ($Background) {
        $installed = Read-KeyValueFile $installedFile
        $have = Get-Value $installed 'commit' ''
        if (($new -eq $have) -and (Test-AllBinaries) -and (-not $Force)) {
            Write-Info ('Argos is up to date (' + (Get-ShortCommit $new) + ').')
            return
        }
        if ($new -eq (Read-Text (Get-StatePath 'failed-commit'))) {
            Write-Info ('Commit ' + (Get-ShortCommit $new) + ' failed to build before and is skipped until a newer commit arrives.')
            return
        }
    }

    # Hand over to the newest installer (the one in the fresh checkout), in this same process.
    $stage2Script = Join-Path $source 'installer\install.ps1'
    if (-not (Test-Path -LiteralPath $stage2Script)) {
        throw ('The downloaded source has no installer\install.ps1 (' + $stage2Script + '). Is the branch "' + $script:CurBranch + '" an Argos branch?')
    }
    $forward = @{}
    foreach ($k in $script:Bound.Keys) {
        if ($k -ne 'Stage2' -and $k -ne 'InstallDir') { $forward[$k] = $script:Bound[$k] }
    }
    $forward['InstallDir'] = $script:ArgosHome
    if ($script:Confirmed) { $forward['Yes'] = $true }
    $global:LASTEXITCODE = 0
    & $stage2Script @forward -Stage2
    $script:ExitCode = [int]$LASTEXITCODE
}

# ---------------------------------------------------------------------------------------------
# Stage 2: build, install programs, integrate with Windows
# ---------------------------------------------------------------------------------------------
function Remove-OldBinaries {
    # Leftovers of earlier replace-while-running installs; locked ones are retried next time.
    $bin = Get-BinDir
    if (-not (Test-Path -LiteralPath $bin)) { return }
    foreach ($f in @(Get-ChildItem -LiteralPath $bin -Filter '*.old-*' -ErrorAction SilentlyContinue)) {
        Remove-Item -LiteralPath $f.FullName -Force -ErrorAction SilentlyContinue
    }
}

function Install-Programs {
    # A running .exe cannot be overwritten but can be renamed: copy to NAME.new, move the old file
    # to NAME.old-N, rename NAME.new into place. The folder never lacks a binary.
    $bin = Get-BinDir
    $release = Join-Path (Join-Path (Get-SourceDir) 'target') 'release'
    if (-not (Test-Path -LiteralPath $bin)) { New-Item -ItemType Directory -Path $bin -Force | Out-Null }
    Remove-OldBinaries
    foreach ($name in $script:Binaries) {
        $src = Join-Path $release $name
        if (-not (Test-Path -LiteralPath $src)) { throw ('The build did not produce ' + $src) }
        $dest = Join-Path $bin $name
        $new = $dest + '.new'
        Copy-Item -LiteralPath $src -Destination $new -Force
        $old = $null
        if (Test-Path -LiteralPath $dest) {
            $n = 1
            while (Test-Path -LiteralPath ($dest + '.old-' + $n)) { $n++ }
            $old = $dest + '.old-' + $n
            Move-Item -LiteralPath $dest -Destination $old -Force
        }
        try {
            # An antivirus scanner can hold the new file for a moment.
            for ($try = 1; ; $try++) {
                try {
                    Move-Item -LiteralPath $new -Destination $dest -Force
                    break
                } catch {
                    if ($try -ge 5) { throw }
                    Start-Sleep -Seconds 1
                }
            }
        } catch {
            if ($old -and (-not (Test-Path -LiteralPath $dest))) {
                Move-Item -LiteralPath $old -Destination $dest -Force -ErrorAction SilentlyContinue
            }
            throw
        }
    }
}

function New-Shortcut {
    param([string]$Path, [string]$Target, [string]$Arguments, [string]$WorkDir, [string]$Icon, [string]$Description)
    $dir = Split-Path -Parent $Path
    if (-not (Test-Path -LiteralPath $dir)) { New-Item -ItemType Directory -Path $dir -Force | Out-Null }
    $ws = New-Object -ComObject WScript.Shell
    $s = $ws.CreateShortcut($Path)
    $s.TargetPath = $Target
    $s.Arguments = $Arguments
    $s.WorkingDirectory = $WorkDir
    $s.IconLocation = $Icon + ',0'
    $s.Description = $Description
    $s.Save()
}

function Initialize-NativeHelper {
    # One C# helper class with two Windows calls; defined at most once per session.
    if ('ArgosNative' -as [type]) { return }
    Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
public static class ArgosNative {
    [DllImport("user32.dll", SetLastError = true, CharSet = CharSet.Auto)]
    public static extern IntPtr SendMessageTimeout(IntPtr hWnd, uint Msg, UIntPtr wParam, string lParam, uint fuFlags, uint uTimeout, out UIntPtr lpdwResult);
    [DllImport("shell32.dll")]
    public static extern void SHChangeNotify(int wEventId, uint uFlags, IntPtr dwItem1, IntPtr dwItem2);
}
"@
}

function Send-EnvironmentChange {
    try {
        Initialize-NativeHelper
        $r = [UIntPtr]::Zero
        [void][ArgosNative]::SendMessageTimeout([IntPtr]0xffff, 0x1A, [UIntPtr]::Zero, 'Environment', 2, 5000, [ref]$r)
    } catch {
        Write-Warn ('Could not tell Windows about the PATH change: ' + $_.Exception.Message)
    }
}

function Send-AssociationChange {
    try {
        Initialize-NativeHelper
        [ArgosNative]::SHChangeNotify(0x08000000, 0, [IntPtr]::Zero, [IntPtr]::Zero)
    } catch {
        Write-Warn ('Could not tell Windows about the file association: ' + $_.Exception.Message)
    }
}

function Get-UserPathRaw {
    # The unexpanded user PATH (keeps %VARS% and the REG_EXPAND_SZ type intact when written back).
    return [string](Get-Item -LiteralPath 'HKCU:\Environment').GetValue('Path', '', 'DoNotExpandEnvironmentNames')
}

function Set-UserPathRaw {
    param([string]$Value)
    Set-ItemProperty -LiteralPath 'HKCU:\Environment' -Name 'Path' -Value $Value -Type ExpandString
}

function Add-UserPath {
    param([string]$Dir)
    $raw = Get-UserPathRaw
    if (-not (Test-PathContains $raw $Dir)) {
        $new = $Dir
        if ($raw.Trim().Length -gt 0) { $new = $raw.TrimEnd(';') + ';' + $Dir }
        Set-UserPathRaw $new
        Send-EnvironmentChange
    }
    if (-not (Test-PathContains $env:Path $Dir)) { $env:Path = $env:Path + ';' + $Dir }
}

function Remove-UserPath {
    param([string]$Dir)
    $raw = Get-UserPathRaw
    if (Test-PathContains $raw $Dir) {
        $want = $Dir.TrimEnd('\').ToLowerInvariant()
        $keep = @()
        foreach ($e in ($raw -split ';')) {
            if ($e.Trim().Length -eq 0) { continue }
            if ($e.Trim().TrimEnd('\').ToLowerInvariant() -ne $want) { $keep += $e }
        }
        Set-UserPathRaw ($keep -join ';')
        Send-EnvironmentChange
    }
}

function Set-RegValue {
    param([string]$Key, [string]$Name, $Value, [string]$Type = 'String')
    New-ItemProperty -LiteralPath $Key -Name $Name -Value $Value -PropertyType $Type -Force | Out-Null
}

function New-RegKey {
    param([string]$Key)
    if (-not (Test-Path -LiteralPath $Key)) { New-Item -Path $Key -Force | Out-Null }
}

function Get-WorkspaceVersion {
    $toml = Join-Path (Get-SourceDir) 'Cargo.toml'
    if (-not (Test-Path -LiteralPath $toml)) { return '' }
    $text = Get-Content -LiteralPath $toml -Raw
    $i = $text.IndexOf('[workspace.package]')
    if ($i -lt 0) { return '' }
    $section = $text.Substring($i + '[workspace.package]'.Length)
    $m = [regex]::Match($section, '(?m)^\[')
    if ($m.Success) { $section = $section.Substring(0, $m.Index) }
    $v = [regex]::Match($section, '(?m)^\s*version\s*=\s*"([^"]+)"')
    if ($v.Success) { return $v.Groups[1].Value }
    return ''
}

function Get-HomeArgument {
    # Shortcuts and the Apps entry must find a non-default home again.
    if (Test-IsDefaultHome) { return '' }
    return (' -InstallDir "' + $script:ArgosHome + '"')
}

function Get-AssociationState {
    # The registry values of the .argos association, as one string to compare before and after.
    $parts = @()
    foreach ($k in @('HKCU:\Software\Classes\.argos', 'HKCU:\Software\Classes\Argos.Project\DefaultIcon', 'HKCU:\Software\Classes\Argos.Project\shell\open\command')) {
        $item = Get-Item -LiteralPath $k -ErrorAction SilentlyContinue
        if ($item) { $parts += [string]$item.GetValue('') } else { $parts += '<none>' }
    }
    return ($parts -join '|')
}

function Install-Integration {
    param([string]$Commit)
    $h = $script:ArgosHome
    $icon = Join-Path $h 'argos.ico'
    $launcher = Join-Path (Join-Path $h 'bin') 'argos-launcher.exe'
    $installer = Join-Path $h 'install.ps1'
    $homeArg = Get-HomeArgument

    # Start menu
    $programs = [Environment]::GetFolderPath('Programs')
    New-Shortcut (Join-Path $programs 'Argos.lnk') $launcher '' $env:USERPROFILE $icon 'Scientific data analysis and graphing'
    $updArgs = '-NoProfile -ExecutionPolicy Bypass -File "' + $installer + '" -Update -PauseAtEnd' + $homeArg
    New-Shortcut (Join-Path $programs 'Update Argos.lnk') $script:PowerShellExe $updArgs $env:USERPROFILE $icon 'Download and install the newest Argos now'

    # Desktop: created only on an interactive first install; later runs only refresh an existing one,
    # so users who deleted it do not get it back.
    $desktopLnk = Join-Path ([Environment]::GetFolderPath('Desktop')) 'Argos.lnk'
    $create = ((-not $Background) -and (-not $Update) -and (-not $NoDesktopShortcut))
    if ($create -or (Test-Path -LiteralPath $desktopLnk)) {
        New-Shortcut $desktopLnk $launcher '' $env:USERPROFILE $icon 'Scientific data analysis and graphing'
    }

    # PATH
    if (-not $NoPath) { Add-UserPath (Get-BinDir) }

    # .argos file association (per user). Explorer is told only when something changed, so a background
    # update does not compile the native helper or refresh icons for nothing.
    $assocBefore = Get-AssociationState
    $progId = 'HKCU:\Software\Classes\Argos.Project'
    New-RegKey $progId
    Set-Item -LiteralPath $progId -Value 'Argos project'
    New-RegKey ($progId + '\DefaultIcon')
    Set-Item -LiteralPath ($progId + '\DefaultIcon') -Value ($icon + ',0')
    New-RegKey ($progId + '\shell\open\command')
    Set-Item -LiteralPath ($progId + '\shell\open\command') -Value ('"' + $launcher + '" "%1"')
    $ext = 'HKCU:\Software\Classes\.argos'
    New-RegKey $ext
    New-RegKey ($ext + '\OpenWithProgids')
    Set-RegValue ($ext + '\OpenWithProgids') 'Argos.Project' '' 'String'
    $cur = [string](Get-Item -LiteralPath $ext).GetValue('')
    if ($cur -eq '' -or $cur -eq 'Argos.Project') { Set-Item -LiteralPath $ext -Value 'Argos.Project' }
    if ((Get-AssociationState) -ne $assocBefore) { Send-AssociationChange }

    # Entry in Settings > Apps
    $key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Argos'
    New-RegKey $key
    $ver = Get-WorkspaceVersion
    $display = (Get-ShortCommit $Commit)
    if ($ver) { $display = $ver + ' (' + (Get-ShortCommit $Commit) + ')' }
    $uninstArgs = '-NoProfile -ExecutionPolicy Bypass -File "' + $installer + '" -Uninstall' + $homeArg
    $sizeKb = 0
    $m = Get-ChildItem -LiteralPath (Get-BinDir) -File -ErrorAction SilentlyContinue | Measure-Object -Property Length -Sum
    if ($m -and $m.Sum) { $sizeKb = [int]($m.Sum / 1KB) }
    Set-RegValue $key 'DisplayName' 'Argos'
    Set-RegValue $key 'DisplayVersion' $display
    Set-RegValue $key 'Publisher' 'Argos contributors'
    Set-RegValue $key 'DisplayIcon' $icon
    Set-RegValue $key 'InstallLocation' $h
    Set-RegValue $key 'UninstallString' ('"' + $script:PowerShellExe + '" ' + $uninstArgs + ' -PauseAtEnd')
    Set-RegValue $key 'QuietUninstallString' ('"' + $script:PowerShellExe + '" ' + $uninstArgs)
    Set-RegValue $key 'NoModify' 1 'DWord'
    Set-RegValue $key 'NoRepair' 1 'DWord'
    Set-RegValue $key 'EstimatedSize' $sizeKb 'DWord'
    Set-RegValue $key 'URLInfoAbout' 'https://github.com/Electrochemistry-Undergrads/OriginRust'
}

function Show-UpdateToast {
    # Best effort: a notification that Argos was updated; any failure is only logged.
    try {
        [void][Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime]
        [void][Windows.Data.Xml.Dom.XmlDocument, Windows.Data.Xml.Dom.XmlDocument, ContentType = WindowsRuntime]
        $tpl = [Windows.UI.Notifications.ToastNotificationManager]::GetTemplateContent([Windows.UI.Notifications.ToastTemplateType]::ToastText02)
        $nodes = $tpl.GetElementsByTagName('text')
        [void]$nodes.Item(0).AppendChild($tpl.CreateTextNode('Argos was updated'))
        [void]$nodes.Item(1).AppendChild($tpl.CreateTextNode('Restart Argos to use the new version.'))
        $toast = [Windows.UI.Notifications.ToastNotification]::new($tpl)
        $appId = '{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\WindowsPowerShell\v1.0\powershell.exe'
        [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier($appId).Show($toast)
    } catch {
        Write-Info ('Could not show the notification: ' + $_.Exception.Message)
    }
}

function Invoke-Stage2 {
    Initialize-Home
    Initialize-Settings
    $h = $script:ArgosHome
    $source = Get-SourceDir
    if (-not (Test-Path -LiteralPath (Join-Path $source '.git'))) { throw ('There is no Argos source in ' + $source + '.') }

    # 1. Prerequisites
    Assert-Prerequisites $false
    $script:Git = Find-Git
    if (-not $script:Git) { throw 'Git was not found.' }
    Assert-RustVersion

    $script:CurBranch = Resolve-Branch
    $commit = Get-HeadCommit
    if (-not $commit) { throw 'Could not read the commit of the Argos source.' }
    $installedFile = Get-StatePath 'installed.txt'
    $hadInstall = Test-Path -LiteralPath $installedFile
    $installed = Read-KeyValueFile $installedFile
    $oldCommit = Get-Value $installed 'commit' ''

    # 2. Is a build needed?
    $needBuild = ($Force -or ($oldCommit -ne $commit) -or (-not (Test-AllBinaries)))
    if (-not $needBuild) {
        Write-Info ('Argos is up to date (' + (Get-ShortCommit $commit) + ').')
    } else {
        # 3. Build
        Write-Step ('Building Argos ' + (Get-ShortCommit $commit))
        if ((-not $Background) -and (-not $hadInstall)) {
            Write-Info 'The first build takes several minutes. Later updates are much faster.'
        }
        $env:CARGO_TARGET_DIR = Join-Path $source 'target'
        Remove-Item -LiteralPath 'Env:\CARGO_BUILD_TARGET' -ErrorAction SilentlyContinue
        $cargo = Find-Cargo
        if (-not $cargo) { throw 'cargo was not found.' }
        $cargoArgs = @('build', '--release')
        foreach ($p in $script:Packages) { $cargoArgs += @('-p', $p) }
        Push-Location -LiteralPath $source
        try {
            $code = Invoke-Tool $cargo $cargoArgs
        } finally {
            Pop-Location
        }
        $failedFile = Get-StatePath 'failed-commit'
        if ($code -ne 0) {
            Write-Text $failedFile $commit
            throw ('The build failed; Argos keeps the version it had. Details: ' + $script:LogFile + ' (interactive runs: see the output above).')
        }
        Remove-Item -LiteralPath $failedFile -Force -ErrorAction SilentlyContinue

        # 4. Install the programs
        Write-Step 'Installing the programs'
        Install-Programs
    }

    # 5. Icon and a copy of this installer (the launcher, Update Argos and Uninstall run the copy)
    $ico = Join-Path $source 'crates\app\assets\icon\argos.ico'
    if (Test-Path -LiteralPath $ico) { Copy-Item -LiteralPath $ico -Destination (Join-Path $h 'argos.ico') -Force }
    $selfCopy = Join-Path $h 'install.ps1'
    if ($PSCommandPath -and ((Resolve-AbsolutePath $PSCommandPath) -ine (Resolve-AbsolutePath $selfCopy))) {
        Copy-Item -LiteralPath $PSCommandPath -Destination $selfCopy -Force
    }

    # 6. Integration (every run, so a later push can add new entries)
    Write-Step 'Setting up the Start menu, PATH and file association'
    Install-Integration $commit

    # 7. Record what is installed
    $subject = Invoke-ToolCapture $script:Git @('-C', $source, 'log', '-1', '--format=%s')
    $subject = ($subject -split "`r?`n")[0]
    $version = Get-WorkspaceVersion
    $lines = @(
        ('commit=' + $commit),
        ('branch=' + $script:CurBranch),
        ('version=' + $version),
        ('date=' + (Get-Date).ToUniversalTime().ToString('yyyy-MM-ddTHH:mm:ssZ')),
        ('subject=' + $subject)
    )
    Write-Text $installedFile (($lines -join "`n") + "`n")
    Remove-OldBinaries

    # 8. Finish
    if ($Background) {
        if ($oldCommit -ne $commit) {
            Write-Info ('Argos was updated to ' + (Get-ShortCommit $commit) + '.')
            Show-UpdateToast
        }
    } else {
        $bin = Get-BinDir
        Write-Host ''
        Write-Host ('Argos ' + $version + ' (' + (Get-ShortCommit $commit) + ') is installed in ' + $h) -ForegroundColor Green
        Write-Host '  Start it from the Start menu: Argos. To keep it on the taskbar, right-click that entry'
        Write-Host '  and choose Pin to taskbar (pin the Start menu entry, not a running window).'
        Write-Host '  Update now: Start menu > Update Argos. Argos also checks for updates when it starts.'
        Write-Host '  Uninstall: Settings > Apps > Argos.'
        Write-Host ('  For AI assistants: claude mcp add argos -- "' + (Join-Path $bin 'argos-mcp.exe') + '" --root C:\path\to\my\data')
        if ((-not $NoLaunch) -and (-not $Update)) {
            try {
                Start-Process -FilePath (Join-Path $bin 'argos-launcher.exe') -WorkingDirectory $env:USERPROFILE
            } catch {
                Write-Warn ('Could not start Argos: ' + $_.Exception.Message)
            }
        }
    }
}

# ---------------------------------------------------------------------------------------------
# -Status
# ---------------------------------------------------------------------------------------------
function Invoke-StatusReport {
    $script:ArgosHome = Resolve-ArgosHome
    $h = $script:ArgosHome
    Write-Host ('Install folder:  ' + $h)
    Write-Host ('Programs folder: ' + (Get-BinDir))
    $inst = Read-KeyValueFile (Get-StatePath 'installed.txt')
    if ($inst.Count -eq 0) {
        Write-Host 'Installed:       no (state\installed.txt not found)'
    } else {
        foreach ($k in @('commit', 'branch', 'version', 'date', 'subject')) {
            Write-Host (('Installed {0,-8}' -f ($k + ':')) + (Get-Value $inst $k ''))
        }
    }
    $set = Read-KeyValueFile (Get-SettingsPath) -StripComments
    Write-Host ('Settings:        auto_update=' + (Get-Value $set 'auto_update' 'on') + ', check_hours=' + (Get-Value $set 'check_hours' '1') + ', branch=' + (Get-Value $set 'branch' $script:DefaultBranch))
    $lc = Get-StatePath 'last-check'
    if (Test-Path -LiteralPath $lc) {
        Write-Host ('Last check:      ' + (Get-Item -LiteralPath $lc).LastWriteTime.ToString('yyyy-MM-dd HH:mm:ss'))
    } else {
        Write-Host 'Last check:      never'
    }
    $lock = Join-Path $h 'update.lock'
    if ((Test-Path -LiteralPath $lock) -and (-not (Test-LockStale $lock))) {
        Write-Host 'Update running:  yes'
    } else {
        Write-Host 'Update running:  no'
    }
    $failed = Read-Text (Get-StatePath 'failed-commit')
    if ($failed) { Write-Host ('Failed commit:   ' + $failed + ' (skipped by background updates)') }
    $log = Join-Path (Join-Path $h 'logs') 'update.log'
    if (Test-Path -LiteralPath $log) {
        Write-Host ''
        Write-Host 'Last lines of logs\update.log:'
        foreach ($l in @(Get-Content -LiteralPath $log -Tail 20)) { Write-Host ('  ' + $l) }
    }
}

# ---------------------------------------------------------------------------------------------
# -Uninstall
# ---------------------------------------------------------------------------------------------
function Get-ArgosProcesses {
    $list = @()
    $prefix = $script:ArgosHome + '\'
    # argos-mcp can be running for an AI assistant long after Argos was closed; it holds its .exe too.
    foreach ($p in @(Get-Process -Name 'argos-app', 'argos-launcher', 'argos', 'argos-mcp' -ErrorAction SilentlyContinue)) {
        $path = $null
        try { $path = $p.Path } catch { }
        if ($path -and $path.StartsWith($prefix, [StringComparison]::OrdinalIgnoreCase)) { $list += $p }
    }
    return $list
}

function Invoke-UninstallAll {
    # Never stand in a folder we are about to delete.
    Set-Location -LiteralPath $env:TEMP
    $script:ArgosHome = Resolve-ArgosHome   # no Initialize-Home: it would create folders
    $h = $script:ArgosHome

    # Safety: only remove a folder that looks like an Argos installation.
    $looksLikeArgos = ((Test-Path -LiteralPath (Join-Path $h 'state')) -or (Test-Path -LiteralPath (Join-Path $h 'settings.conf')) -or (Test-Path -LiteralPath (Join-Path $h 'install.ps1')) -or (Test-Path -LiteralPath (Join-Path $h 'bin')))
    if (-not $looksLikeArgos) { throw ('Nothing to uninstall: ' + $h + ' does not look like an Argos installation.') }

    Write-Step 'Uninstalling Argos'
    # A background update writes into the folder; let it finish first.
    if (-not (Enter-Lock)) { throw 'An update of Argos is running. Try again when it has finished.' }
    $procs = @(Get-ArgosProcesses)
    if ($procs.Count -gt 0) {
        if ($Background -or $Yes) {
            Write-Info 'Closing Argos.'
        } else {
            Write-Info 'Argos (or the argos-mcp server of an AI assistant) is running and must be closed first.'
            if (-not (Confirm-Yes 'Close it now?')) { throw 'Cancelled: close Argos and run the uninstaller again.' }
        }
        foreach ($p in $procs) { Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue }
        Start-Sleep -Seconds 2
    }

    $programs = [Environment]::GetFolderPath('Programs')
    foreach ($n in @('Argos.lnk', 'Update Argos.lnk')) {
        Remove-Item -LiteralPath (Join-Path $programs $n) -Force -ErrorAction SilentlyContinue
    }
    $desktopLnk = Join-Path ([Environment]::GetFolderPath('Desktop')) 'Argos.lnk'
    if (Test-Path -LiteralPath $desktopLnk) {
        try {
            $ws = New-Object -ComObject WScript.Shell
            $target = $ws.CreateShortcut($desktopLnk).TargetPath
            if ($target -and $target.StartsWith($h + '\', [StringComparison]::OrdinalIgnoreCase)) {
                Remove-Item -LiteralPath $desktopLnk -Force
            }
        } catch {
            Write-Warn ('Could not check the desktop shortcut: ' + $_.Exception.Message)
        }
    }

    try { Remove-UserPath (Get-BinDir) } catch { Write-Warn ('Could not clean the PATH: ' + $_.Exception.Message) }

    $progId = 'HKCU:\Software\Classes\Argos.Project'
    if (Test-Path -LiteralPath $progId) { Remove-Item -LiteralPath $progId -Recurse -Force -ErrorAction SilentlyContinue }
    $ext = 'HKCU:\Software\Classes\.argos'
    if (Test-Path -LiteralPath $ext) {
        $owp = $ext + '\OpenWithProgids'
        if (Test-Path -LiteralPath $owp) {
            Remove-ItemProperty -LiteralPath $owp -Name 'Argos.Project' -ErrorAction SilentlyContinue
        }
        $cur = [string](Get-Item -LiteralPath $ext).GetValue('')
        if ($cur -eq 'Argos.Project') { Set-Item -LiteralPath $ext -Value '' }
    }
    Send-AssociationChange

    $key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Argos'
    if (Test-Path -LiteralPath $key) { Remove-Item -LiteralPath $key -Recurse -Force -ErrorAction SilentlyContinue }

    # The folder itself; programs that are still closing can hold files for a moment.
    $removed = $false
    for ($i = 1; $i -le 5; $i++) {
        Remove-Item -LiteralPath $h -Recurse -Force -ErrorAction SilentlyContinue
        if (-not (Test-Path -LiteralPath $h)) { $removed = $true; break }
        # Windows PowerShell 5.1 cannot delete paths longer than 260 characters, which a build folder
        # can have; rd can, with the \\?\ prefix.
        [void](Invoke-ToolCapture 'cmd.exe' @('/d', '/c', 'rd', '/s', '/q', ('\\?\' + $h)))
        if (-not (Test-Path -LiteralPath $h)) { $removed = $true; break }
        Start-Sleep -Seconds 2
    }
    $script:LogFile = $null
    if ($removed) {
        Write-Info 'Argos was removed.'
    } else {
        Write-Warn ('Some files could not be deleted. Close everything that uses Argos and delete this folder by hand: ' + $h)
        $script:ExitCode = 1
    }
    Write-Info 'Kept: Argos''s own data and recovery files (%LOCALAPPDATA%\Argos and %APPDATA%\Argos), your projects, and Git, Rust and the Build Tools.'
}

# ---------------------------------------------------------------------------------------------
# Entry
# ---------------------------------------------------------------------------------------------
function Invoke-Main {
    if ($Status) {
        Invoke-StatusReport
    } elseif ($Uninstall) {
        Invoke-UninstallAll
    } elseif ($Stage2) {
        Invoke-Stage2
    } else {
        Invoke-Stage1
    }
}

try {
    Invoke-Main
} catch {
    $msg = $_.Exception.Message
    Write-Fail $msg
    if ($Background -and $script:LogFile) {
        try { Add-Content -LiteralPath $script:LogFile -Value ((Get-Date -Format 'yyyy-MM-dd HH:mm:ss') + ' ' + $_.ScriptStackTrace) } catch { }
    }
    $script:ExitCode = 1
} finally {
    Exit-Lock
}

# Stage 2 runs inside stage 1's process: only the outermost run waits for Enter.
if ($PauseAtEnd -and (-not $Stage2) -and (-not $Background)) {
    try { [void](Read-Host 'Press Enter to close') } catch { }
}
exit $script:ExitCode
