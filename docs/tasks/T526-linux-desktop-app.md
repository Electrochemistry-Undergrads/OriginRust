# T526: Build and run the desktop app on Linux

**Status:** open (added 2026-11-30). The CLI, MCP server and library crates already build and pass their tests on
Linux (CI runs on `ubuntu-latest`), but the desktop app (`sheaf-app`) is only supported on macOS and Windows and is
left out of CI.
**Size:** M.

## Goal

`cargo run --release -p sheaf-app` builds and opens a working window on a current Linux desktop (X11 and Wayland),
with file dialogs, clipboard and printing working or clearly disabled, and CI checks that the app crate keeps
compiling on Linux.

## Origin facts

None: Origin has no Linux build. This is a platform task, not a parity task.

## Where

- `crates/app/Cargo.toml`: `eframe` is pulled in with `default-features = false` and only `glow`, `default_fonts`
  and `accesskit`. On Linux, winit needs eframe's `x11` and/or `wayland` feature, so the app probably does not
  compile there now (read from the manifest, not yet tried). `rfd` 0.15 uses GTK3 by default on Linux.
- `crates/app/src/main.rs`: `#[cfg(target_os = "macos")]` startup code and the window/taskbar icon.
- `crates/app/src/app.rs`: the print entry points (`#[cfg(windows)]` metafile printing, `#[cfg(target_os = "macos")]`
  PDFKit panel); everything else falls back to `winprint.rs`, which sends a PDF to `lp`.
- `crates/app/src/winclip.rs`: Copy Page puts a metafile next to the bitmap on Windows only.
- `crates/app/src/recent.rs`: a `#[cfg(unix)]` branch (check it is right for Linux, not only macOS).
- `crates/app/build.rs`: the Windows icon resource (should already be a no-op on Linux).
- `.github/workflows/ci.yml`: excludes `sheaf-app` from clippy and test on the Linux runner.
- `README.md`: "macOS · Windows" badge and Get started section.

## Steps

1. Add a Linux-only `eframe` dependency entry (`[target.'cfg(target_os = "linux")'.dependencies]`) that turns on
   `x11` and `wayland`, leaving the macOS and Windows feature sets unchanged.
2. Build `sheaf-app` on Linux (a Linux machine, VM or container with the X11/Wayland/GTK3/xkbcommon development
   packages). Fix every compile error; keep fixes behind `cfg` so the other platforms are untouched.
3. Run it: open a CSV and an `.opj`, make and export a graph, use File > Open/Save dialogs, copy and paste cells,
   Copy Page, and File > Print on a sheet and a graph. Record what works.
4. Printing: confirm the `lp` path works for both sheets and graphs, or show a clear message when no printer
   or `lp` is present. Copy Page without a metafile should still put the bitmap on the clipboard.
5. CI: add a job (or step) that installs the needed packages and runs
   `cargo clippy -p sheaf-app --all-targets -- -D warnings` and `cargo build -p sheaf-app` on Linux. Run the
   `egui_kittest` UI tests there if they work headless; otherwise build only and say why.
6. Docs: README badge and Get started (the packages to install on Debian/Ubuntu and Fedora), and a note in
   `docs/ROADMAP.md`.

## Done when

- `sheaf-app` builds and opens on Linux under X11 and Wayland.
- Open/Save dialogs, clipboard copy/paste and image/PDF export work; printing works through `lp` or says why not.
- CI compiles and lints `sheaf-app` on Linux.
- README lists Linux and its build packages.
- The macOS and Windows builds are unchanged (the checks in README step 6 pass on both).

## Don't

- Don't change the macOS or Windows `eframe` features or printing paths.
- Don't add a Linux app bundle (AppImage, Flatpak, .deb) in this task; that is a separate packaging task.
- Don't claim Wayland or X11 works without running it on that session type.
