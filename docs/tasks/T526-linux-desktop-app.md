# T526: Build and run the desktop app on Linux

**Status:** partly done 2026-12-02 (Claude Windows "claude:3", claim name T526-linux). The app's Linux-only
dependency features and a Linux CI job are in. On GitHub's `ubuntu-latest` runner (2026-12-02, run 46805012668, main
370c8052) `sheaf-app` passes strict Clippy, **builds and links**, and **all 1636 UI tests pass** headless, with no
extra system packages. It has **not been run on a Linux desktop** (X11 or Wayland): this computer has no Linux, WSL or
Docker. Do not list Linux as supported (README badge) until someone has run it there. See "Progress" below.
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
  compile there now (read from the manifest, not yet tried). `rfd` 0.15's default Linux backend is the XDG
  desktop portal (pure Rust, `ashpd`), falling back to `zenity`; GTK3 is only its optional `gtk3` feature
  (corrected 2026-11-30).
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

## Progress (2026-11-30, claude:3)

Done on Windows, without a Linux system:

- `crates/app/Cargo.toml`: a `[target.'cfg(target_os = "linux")'.dependencies]` entry turns on eframe's `x11` and
  `wayland` features, and a Linux-only `winit` entry turns on `wayland-dlopen` (libwayland-client is loaded at start,
  as eframe's defaults do; without it the build links libwayland-client and needs its development package) and
  `wayland-csd-adwaita` (the window title bar on compositors that leave it to the app, such as GNOME on Wayland).
  `cargo tree` for `x86_64-pc-windows-msvc` and `aarch64-apple-darwin` lists the same packages with the same features
  as before (1192 and 1348 lines, no difference), so the Windows and macOS builds are unchanged. `Cargo.lock` gains
  the Linux-only packages (wayland, x11rb, ashpd/zbus, sctk-adwaita, ...); no existing version changed.
- `crates/app/src/winprint.rs`: when `lp` is missing (no CUPS), File > Print says so and suggests exporting a PDF
  instead of "lp could not be started: No such file or directory".
- `.github/workflows/ci.yml`: a new `app-linux` job on `ubuntu-latest` runs `cargo clippy -p sheaf-app --all-targets
  -- -D warnings`, `cargo build -p sheaf-app` and `cargo test -p sheaf-app`. Its first run (2026-12-02, run
  46805012668 on main 370c8052) passed all three with no extra packages installed: the build links, and the UI
  tests ran headless, 1636 passed, 0 failed. The test step was then made required (it had `continue-on-error`).
- `tools/linux-check/check.sh` (Git Bash): `cargo clippy -p sheaf-app --all-targets --target x86_64-unknown-linux-gnu
  -- -D warnings` from Windows, with stand-ins for the C compiler, archiver and pkg-config that some build scripts
  call (psm through stacker; cargo check never links). It passes. Needs `rustup target add x86_64-unknown-linux-gnu`.

Checked by reading the code (not run): the platform code already has Linux paths. Printing (sheets, graphs, layout
pages) goes to `lp` as a PDF (`#[cfg(not(windows))]`); Copy Page puts only the bitmap on the clipboard; the private
worksheet clipboard form is Windows-only and other platforms paste the lossless text; recovery, settings, recent
files and themes use `$XDG_DATA_HOME`/`$XDG_CONFIG_HOME` (tested in `sheaf-io` on the Linux CI runner); the build
script embeds the icon only for Windows; `with_app_id("sheaf")` is set for Wayland.

**Not verified** (needs a Linux desktop):

- That `sheaf-app` opens a window under X11 and under Wayland (and that the GNOME title bar appears). Building,
  linking and the headless UI tests are verified in CI (above).
- File dialogs: they need a running xdg-desktop-portal with a backend (GNOME, KDE or GTK portal) or `zenity`;
  without either, rfd returns no file and nothing happens (no message).
- Clipboard copy/paste of cells and Copy Page (arboard on X11, smithay-clipboard on Wayland).
- Printing through `lp`, image/PDF export, opening a CSV and an `.opj`.
- The window icon: X11 takes it from the app; on Wayland it comes from a `.desktop` file named `sheaf.desktop`
  (the app id is `sheaf`), which the owner's installer writes (`installer/install.sh`, `setup_linux_menu`).

Run-time packages a Linux desktop will most likely need (unverified list): an OpenGL 2+ driver (Mesa) with EGL or
GLX, libxkbcommon, libwayland-client or libX11/libXcursor/libXi/libXrandr, xdg-desktop-portal (or zenity) for file
dialogs, and CUPS (`lp`) for printing.

