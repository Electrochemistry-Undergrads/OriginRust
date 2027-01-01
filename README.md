<p align="center">
  <img src="docs/brand/sheaf.png" width="128" height="128" alt="Argos bronze S logo">
</p>

<h1 align="center">Argos</h1>

<p align="center">
  Scientific data analysis and graphing in a native Rust app.<br>
  Open source, offline, and available on Windows, macOS and Linux.
</p>

Argos brings familiar Origin workflows to an independent desktop app, with workbooks,
scientific plots, curve fitting and data analysis. It also includes a CLI and an MCP server
for AI assistants.

**Early development:** feature coverage and Origin project compatibility are partial.
See the [feature parity table](docs/spec/feature-parity.md) for current limits.

## Download

| Platform | Download |
|---|---|
| Windows 10 or 11 | [Windows ZIP](https://github.com/Electrochemistry-Undergrads/OriginRust/releases/latest/download/Argos-windows.zip) |
| macOS, Apple Silicon | [macOS ZIP](https://github.com/Electrochemistry-Undergrads/OriginRust/releases/latest/download/Argos-macos.zip) |
| macOS, Intel | [macOS Intel ZIP](https://github.com/Electrochemistry-Undergrads/OriginRust/releases/latest/download/Argos-macos-intel.zip) |

For Linux and installation details, see the [installer guide](installer/README.md).

## Features

- Import CSV, Excel, CH Instruments, Ivium and VAMAS data, plus supported Origin projects.
- Create multi-panel and multi-axis graphs; edit axes, legends and annotations.
- Smooth, integrate, subtract baselines, fit peaks and run statistics.
- Fit linear, polynomial and nonlinear models, including global fits.
- Use column formulas, recalculation, sorting and filters.
- Export figures as PNG, SVG, PDF and other formats.

## Get started

Open a data file with **File > Open** or drop it onto the window. Select the Y columns,
then choose **Plot > Line > Line**. For CLI commands, run `argos --help`.

## Build from source

Requires Git and Rust 1.90 or newer, plus the [platform prerequisites](installer/README.md).

```sh
git clone https://github.com/Electrochemistry-Undergrads/OriginRust.git
cd OriginRust
cargo run --release -p argos-app
```

## Documentation

- [AI assistants (MCP)](docs/spec/mcp.md)
- [Origin compatibility](docs/spec/feature-parity.md)
- [Roadmap](docs/ROADMAP.md)
- [Contributing](CONTRIBUTING.md)

## License and credits

Licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE).
See [NOTICE](NOTICE) and [ATTRIBUTION.md](ATTRIBUTION.md) for credits and third-party licenses.

Origin and OriginPro are products of OriginLab. Argos is an independent project and is not
affiliated with, sponsored by, or endorsed by OriginLab.
