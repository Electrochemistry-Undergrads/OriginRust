<p align="center">
  <img src="docs/brand/sheaf.png" width="128" height="128" alt="Argos bronze S logo">
</p>

<h1 align="center">Argos</h1>

<p align="center">
  <b>Scientific data analysis and graphing, Argos: an independent, open-source implementation of Origin and OriginPro workflows, built in Rust.</b><br>
  Workbooks, scientific plots, curve fitting, and data analysis,<br>
  in a native app written in Rust. Open source and offline.
</p>

<p align="center">
  <img alt="Rust" src="https://img.shields.io/badge/built_with-Rust-b7410e?style=flat-square&amp;logo=rust">
  <img alt="macOS · Windows · Linux" src="https://img.shields.io/badge/macOS%20%C2%B7%20Windows%20%C2%B7%20Linux-native-2f7bf5?style=flat-square">
  <a href="#license-and-credits"><img alt="License: MIT OR Apache-2.0" src="https://img.shields.io/badge/license-MIT%20%2F%20Apache--2.0-3a3a3a?style=flat-square"></a>
  <img alt="Early development" src="https://img.shields.io/badge/status-early_development-d69e2e?style=flat-square">
</p>

<p align="center">
  <a href="#current-status">Current status</a> ·
  <a href="#features">Features</a> ·
  <a href="#install">Install</a> ·
  <a href="#update-from-the-terminal">Update</a> ·
  <a href="#get-started">Get started</a> ·
  <a href="#command-line">Command line</a> ·
  <a href="#use-argos-from-claude-or-other-ai-tools">AI tools</a> ·
  <a href="#build-from-source">Build from source</a> ·
  <a href="#documentation">Documentation</a> ·
  <a href="#license-and-credits">License and credits</a>
</p>

<br>

## Current status

**Argos** is the scientific data analysis and graphing app in this repository, **OriginRust**.
It includes a native desktop app, CLI, MCP server and installer.

Argos is in early development, with working workbook, graphing, analysis and fitting workflows.
The [feature parity audit](docs/spec/feature-parity.md), rechecked against the code on 2026-12-23,
records **73 done, 185 partial and 5 missing rows** out of 263. These are grouped audit rows, not
individual feature counts or a claim of full Origin compatibility. The audit did not include a new
interactive app check or new comparisons with Origin.

- **Origin projects:** read `.opj` and `.opju` through the same importer, including supported workbooks,
  graphs, formulas, matrices, Notes and folders. Saving defaults to `.opj`; `.opju` writing is not supported.
- **Platforms:** native app on Windows and macOS; Linux has been checked in virtual X11 and Wayland
  sessions, including file dialogs, clipboard and printing. A person's GNOME/KDE desktop check is still open.
- **Remaining work:** many dialog options and graph details, full Origin file round trips, scripting
  consoles and COM automation remain incomplete or missing. See the
  [parity table](docs/spec/feature-parity.md) for specific limits and the
  [task index](docs/tasks/README.md) for implementation status.

## Features

<table>
  <tr>
    <td width="50%" valign="top">
      <h3>Bring your data</h3>
      Import CH Instruments text and binary files, Ivium potentiostat files (.idf, .ids), CSV and other delimited text, Excel workbooks (.xls, .xlsx, .xlsm), and VAMAS XPS spectra (.vms, .vamas). Ivium time-domain import still needs a real-file check.
    </td>
    <td width="50%" valign="top">
      <h3>Make your figures</h3>
      Overlay curves, build multi-panel and multi-Y graphs, edit axes, legends and annotations, and export PNG, SVG, PDF, EPS, EMF or TIFF. Merge graphs and export multi-page PDFs.
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <h3>Find the signal</h3>
      Integrate, smooth, subtract baselines, find and fit peaks, and run statistics. Fit linear, polynomial and nonlinear models, including global fits with shared parameters and imported .FDF definitions.
    </td>
    <td width="50%" valign="top">
      <h3>Keep your workflow</h3>
      Use column formulas and recalculation, sorting, filters and cell formatting. Work with Origin projects and familiar workbook and graph controls, or automate through the CLI and MCP server.
    </td>
  </tr>
</table>

> [!NOTE]
> Origin/OriginPro feature coverage and project-file compatibility are partial. Some analysis and fit
> conventions have not been compared with Origin. Expect rough edges; Argos is not yet a complete
> replacement for Origin or OriginPro. See the [parity table](docs/spec/feature-parity.md) for current gaps.

## Install

Download the finished app, unpack it and start **Argos**. You need no account and nothing else.

| Your computer | Download |
|---|---|
| Windows 10 or 11 | [Argos-windows.zip](https://github.com/Electrochemistry-Undergrads/OriginRust/releases/latest/download/Argos-windows.zip) (23 MB) |
| Mac with an Apple chip (M1 or newer) | [Argos-macos.zip](https://github.com/Electrochemistry-Undergrads/OriginRust/releases/latest/download/Argos-macos.zip) (20 MB) |
| Mac with an Intel chip | [Argos-macos-intel.zip](https://github.com/Electrochemistry-Undergrads/OriginRust/releases/latest/download/Argos-macos-intel.zip) (22 MB) |

The app is not signed with a paid developer account, so your computer warns you the first time:

- **Windows:** choose **More info**, then **Run anyway**.
- **macOS:** move Argos to Applications and open it once. Close the warning, go to **System Settings > Privacy & Security**
  and choose **Open Anyway**.

Argos then looks for new versions itself and tells you when there is one. The app also holds the
[command line](#command-line) and the server for [AI tools](#use-argos-from-claude-or-other-ai-tools).

### Linux, or build it on your computer

The installer builds Argos from its source code, which needs an internet connection and about 5 GB of free disk space. It adds it to the Start menu (Windows) or Applications
(macOS), and keeps it up to date: when Argos starts, it checks GitHub for new commits and rebuilds in
the background, and the next start uses the new version. It installs what is missing (Git, Rust, and on
Windows the Visual Studio C++ Build Tools) after asking.

- **Windows:** download this repository (**Code > Download ZIP**) and unzip it, then double-click
  `installer\Install Argos.cmd`.
- **macOS:** download and unzip it, then in Terminal run
  `bash ~/Downloads/OriginRust-main/installer/install.sh` (use the folder you unzipped).
- **Linux:** run `bash installer/install.sh` in the unzipped folder. The desktop app has been checked
  in virtual X11 and Wayland sessions. Install the prerequisites listed in the
  [installer notes for Linux](installer/README.md#linux).

The first install takes 10 to 40 minutes. Uninstalling, signing in to GitHub, update settings and how
it works are in [installer/README.md](installer/README.md).

### Update from the terminal

Argos checks for updates when it starts. To update right away, run the command for your system, wait for
it to finish, then quit Argos and open it again.

**macOS** (Terminal):

```bash
bash "$HOME/Library/Application Support/Argos/Installation/install.sh" --update
```

**Windows** (PowerShell):

```powershell
powershell -ExecutionPolicy Bypass -File "$env:LOCALAPPDATA\Programs\Argos\install.ps1" -Update
```

**Linux:**

```bash
bash ~/.local/share/argos/installation/install.sh --update
```

- **See what is installed:** use `--status` instead of `--update` (Windows: `-Status` instead of
  `-Update`). It shows the installed commit, the last check and the end of the update log.
- **Rebuild even when Argos says it is up to date:** add `--force` after `--update` (Windows: `-Force`
  after `-Update`).
- **Git asks you to sign in:** the public repository should not require it. If your installation
  follows a private fork, use an account with access; see the
  [sign-in notes](installer/README.md#macos-11-or-later).
- **The file is not found:** Argos was not installed with the installer in the default folder. Run the
  install step above once, or, if you build from your own clone, [update your clone](#update-your-clone).

## Get started

1. Open a data file: drop it onto the Argos window, or use **File > Open**.
2. Make a graph: select the Y columns by their headers, then choose **Plot > Line > Line**.

## Command line

The installer also installs the `argos` command, which works without the window. On Windows it is on
your `PATH`. On macOS and Linux it is `~/.local/bin/argos`: add `~/.local/bin` to your `PATH`, or type
the full path. In a source clone, type `cargo run --release -p argos-cli --` in place of `argos`.

```sh
# Import data into a project
argos import run1.txt -o experiment.argos --plot

# Import XPS spectra (VAMAS)
argos import sample.vms -o xps.argos --plot

# Export a figure
argos plot run1.txt -o figure.png --dpi 300

# Export every graph of a project as one multi-page PDF (or repeat --graph NAME)
argos export experiment.argos --all-graphs -o figures.pdf

# Analyze and fit
argos analyze integrate run1.txt
argos fit run1.txt --model linear

# Make a paper-sized PDF using the project's Page Setup
argos print experiment.argos --output print.pdf

# Explore the available commands
argos --help
```

Projects save as Origin `.opj` by default, or as `.argos`. When `.opj` cannot hold every detail,
Argos writes a `<name>.opj.argos` companion containing the full project and reports what only it holds.
Keep both files together. Opening the `.opj` uses the companion when it is at least as new as the
`.opj`; saving over an Origin-made file first keeps a `.opj.bak` backup. Imported graph and table
formatting is broader than what the `.opj` writer can preserve for Origin. See the
[project format](docs/spec/project-file-format.md) and
[Origin compatibility limits](docs/spec/feature-parity.md).

## Use Argos from Claude or other AI tools

`argos-mcp` is a Model Context Protocol server. An assistant can import data, read columns, plot,
analyze (every tool of `argos analyze`), fit, export figures and save projects, and offers three
prompts (plot CV files, integrate a peak, fit a curve). It works on a project held by the server and sees
only the folders you give with `--root`; with no `--root` every file path is refused.

The [installer](#install) puts the server on your computer. Add it to Claude Code:

```sh
# Windows (argos-mcp is on PATH)
claude mcp add argos -- argos-mcp --root C:\path\to\my\data

# macOS
claude mcp add argos -- ~/Applications/Argos.app/Contents/MacOS/argos-mcp --root /path/to/my/data

# Linux
claude mcp add argos -- ~/.local/bin/argos-mcp --root /path/to/my/data
```

In a source clone, build the server with `cargo build --release -p argos-mcp` and use
`/path/to/OriginRust/target/release/argos-mcp`.

For Claude Desktop, add this to `claude_desktop_config.json`, with the full path of the server, and
restart the app:

```json
{
  "mcpServers": {
    "argos": {
      "command": "/path/to/argos-mcp",
      "args": ["--root", "/path/to/my/data"]
    }
  }
}
```

### Work on the project that is open in Argos

By default the assistant gets a project of its own, which it saves to a file. To let it work on the
project you have open instead, so you see every change as it happens, start the app with `--mcp` or tick
Tools > AI Assistants (MCP), and give the assistant the attach form of the server:

```sh
claude mcp add argos -- /path/to/argos-mcp --attach --root /path/to/my/data
```

For Claude Desktop use `"args": ["--attach", "--root", "/path/to/my/data"]`. The status bar shows
`AI: connected (1)`; hover it to see which assistant is connected and which folders it named. Each change
is one undo step named `AI: ...` (Edit > Undo, within the 100-step undo limit). Files an assistant writes
are not undone. In this mode it cannot open, create or save projects (you do that), and it never overwrites
a file or touches the files of your open project. Untick the item to disconnect. The folders in `--root`
are chosen by the assistant's own configuration, not by Argos, and only a well-behaved client keeps to
them: turn the link on only while you want an assistant to work, and see
[docs/adr/0013-mcp-attach-live-link.md](docs/adr/0013-mcp-attach-live-link.md) for what it does and does
not protect against.

The tools and their limits are listed in [docs/spec/mcp.md](docs/spec/mcp.md).

## Build from source

These steps build and run Argos from a copy of the source, for development. To simply use Argos, see
[Install](#install).

Requires Git and [Rust](https://www.rust-lang.org/tools/install) 1.90 or newer. On Windows, also install
the C++ build tools and Windows SDK (see [Windows executable icon](#windows-executable-icon)).
On Linux, install a C compiler and `pkg-config`; file dialogs need a desktop portal or `zenity`,
and printing needs CUPS `lp`. See the [Linux setup notes](installer/README.md#linux).

### First time: download, build, and run

Run these commands in the folder where you want to keep Argos. The first launch downloads
dependencies and builds the app, so it can take a few minutes.

```sh
git clone https://github.com/Electrochemistry-Undergrads/OriginRust.git
cd OriginRust
cargo run --release -p argos-app
```

### Run again: use your existing copy

Open a terminal in the `OriginRust` folder you downloaded earlier, then run:

```sh
cargo run --release -p argos-app
```

Cargo reuses the existing build when the code and dependencies have not changed.

### Update your clone

In the `OriginRust` folder:

```sh
git pull
cargo run --release -p argos-app
```

On macOS, if you made `Argos.app` with [`tools/make-macos-app.sh`](#add-argos-to-applications-macos), run
`tools/make-macos-app.sh --install` after `git pull` instead of `cargo run`.

### Add Argos to Applications (macOS)

To start the Argos you built from your own copy like any other app, without a terminal, build its app
bundle once from the `OriginRust` folder (this replaces an `Argos.app` made by the
[installer](#install), which stops updating itself until you run the installer again):

```sh
tools/make-macos-app.sh --install
```

This puts **Argos.app**, with its icon, in your `Applications` folder (the one in your home
folder). Find it with Spotlight (Cmd+Space, type "Argos"), in Launchpad, or in Finder, and drag it
to the Dock to keep it there. To update the app, [update your clone](#update-your-clone). Open files
from inside Argos (File > Open, or drag a file onto the window); double-clicking a data file in
Finder does not open it in Argos yet.

### Open a data file from the terminal

From your existing `OriginRust` folder:

```sh
cargo run --release -p argos-app -- run1.txt
```

### Windows executable icon

Windows builds embed Argos's existing multi-size icon in `argos-app.exe`, so Explorer and
shortcuts can display it. Install the Windows C++ build tools and Windows SDK (including `rc.exe`).
Build with `cargo build --release -p argos-app`; verify the actual executable with
`python tools/check-windows-icon.py target/release/argos-app.exe`. Details are in
[Windows packaging](docs/spec/windows-packaging.md).

### Optional: run the tests

From the `OriginRust` folder:

```sh
cargo test --workspace --locked
```

## Under the hood

- Separate Rust crates hold the workbook model, expression language, analysis, fitting,
  file formats, figure rendering, CLI, MCP server, and desktop UI.
- The desktop interface uses egui/eframe with an OpenGL renderer.
- The desktop app and CLI share the same data, analysis, and rendering crates.
- Origin compatibility is implemented from observed behavior and documented formats;
  current gaps are tracked in the [feature parity table](docs/spec/feature-parity.md).

## Documentation

[Feature parity and gaps](docs/spec/feature-parity.md) ·
[Task status](docs/tasks/README.md) ·
[Roadmap](docs/ROADMAP.md) ·
[Specifications](docs/spec/) ·
[Design decisions](docs/adr/) ·
[Contributing](CONTRIBUTING.md)

New contributors: start with [`HANDOFF.md`](HANDOFF.md), then [`docs/`](docs/).

## License and credits

Argos is dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.
Copyright (c) 2026 Argos contributors. Project notices are in [NOTICE](NOTICE).

Third-party dependencies and their bundled fonts retain their own licenses and notices; see
[ATTRIBUTION.md](ATTRIBUTION.md). The bronze S logo was created by the project owner.

<sub>Origin and OriginPro are products of OriginLab; these names describe compatible workflows and file formats.
Argos is an independent project and is not affiliated with, sponsored by, or endorsed by OriginLab.</sub>
