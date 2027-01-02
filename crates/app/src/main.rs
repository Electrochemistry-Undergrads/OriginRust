//! The desktop application.
//!
//! ```text
//! argos-app                      start with an empty project
//! argos-app lab.argos            open a project (Save writes .opj by default)
//! argos-app old.opj              import the workbooks of an Origin project
//! argos-app run1.txt run2.txt    import data files with default settings and plot them
//! argos-app results.xlsx         import every sheet of an Excel workbook (also .xls, .xlsm)
//! ```
//!
//! It is also the command line and the MCP server, so one program is all there is to install (`src/one_program.rs`):
//!
//! ```text
//! argos-app plot run1.txt -o cv.png    a command of `argos` (`argos-app help` lists them)
//! argos-app mcp --root DIR             the MCP server `argos-mcp`
//! ```
//!
//! The project is autosaved to a recovery folder of Argos's own while it has unsaved changes, and the
//! next start offers it back after a crash (`docs/spec/autosave.md`). `--recovery-dir DIR` uses another
//! folder and `--no-recovery` turns recovery off for the run (no folder is read or written). The backups of saved
//! projects and the copies of unsaved ones are in folders beside it (inside `DIR`), and `--no-recovery` keeps neither.
//!
//! `--mcp` turns on the AI link at start, as Tools > AI Assistants (MCP) does: an assistant started
//! with `argos-mcp --attach` can then work on the open project (`docs/spec/mcp.md` section 11). The
//! switch is never saved, so a run without the flag starts with the link off.
//!
//! Two more options exist so the interface can be checked without a person
//! at the screen: `--screenshot FILE.png` saves a picture of the window after
//! a moment and quits, and `--show ITEM` opens a dialog first (`graph-settings:x`,
//! `graph-settings:plots`, `panel:explorer` (also `-docked`, `-hidden`; `objects`, `messages`,
//! `results`), `hide-plot:2`, `text:1` (the Text window of the first label), `shape:1` (the window of the first drawn object), `column`, `set-values-multiple` (or `set-values-multiple:B,C,D`; the columns of the first workbook, default all but the first), `export`, `import:FILE`, `import-excel:FILE` (with `import-excel-page:mode|header|columns|partial|misc`), `export-excel` (the first workbook), `import-wizard:FILE` (with `import-wizard-page:header|names|file|data|save`), `analysis:smooth`, `analysis-preview:smooth`, `focus:Book1`, `menu:Plot` to
//! hold a top-level menu open (`menu:File>Recent Projects` also opens a submenu), `select-column:B` and `column-menu:B` for the first workbook, `autosave` for Tools > Autosave, `merge-graphs`, `layer-management` and `fit-page` for those windows (the first graph), `zoom:2` (the first graph's window zoomed), `special-filter` for Analysis > Mathematics > Special Filter on the first matrix, `expand-to-matrix` for Worksheet > Convert to Matrix > Expand on the first workbook, `append-sheets` for Worksheet > Append Worksheet on the first workbook (`append-sheets:row` with By Row chosen), `simulate` or `simulate:FUNCTION` for Analysis > Fitting > Simulate Curve).

// In release builds on Windows, do not open a console window next to the app.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod actions;
mod app;
mod autosave;
mod buttons;
mod cell_link_clip;
mod custom_colors;
mod data_tools;
mod dialogs;
mod file_dialog;
mod format_clip_ui;
mod formula_bar;
mod gadget;
mod gadget_cluster;
mod gadget_cursor;
mod gadget_rise;
mod graph_rotate;
mod graph_scale;
mod graph_view;
mod graph_zoom;
mod grid;
mod layer_drag;
mod layout_clip;
mod layout_view;
mod licences;
#[cfg(target_os = "linux")]
mod linuxclip;
mod live;
#[cfg(target_os = "macos")]
mod macprint;
mod matrix_view;
mod menus;
mod mru;
mod notes_view;
mod obj_align;
mod object_format;
mod one_program;
mod page_snap;
mod panels;
mod plot_hold;
mod project_find;
mod reader;
mod recent;
mod shape_clip;
mod sticky_view;
mod switcher;
mod text_format;
mod theme;
mod toolbar;
mod updater;
mod view_modes;
mod winclip;
mod winprint;
mod wks_clipboard;
mod worksheet_fonts;
mod worksheet_format;
mod worksheet_layout;
mod workspace;

use argos_io::safety_copies;
use std::path::PathBuf;

/// Argos's icon (the owner's S logo in paper white on a rust tile, made by `tools/make-icon.py`). eframe shows it on the
/// window, in the macOS Dock and in the Windows taskbar, also when the app is started with `cargo run`.
const ICON_PNG: &[u8] = include_bytes!("../assets/icon/argos-256.png");

fn app_icon() -> eframe::egui::IconData {
    eframe::icon_data::from_png_bytes(ICON_PNG).unwrap_or_default()
}

fn main() -> std::process::ExitCode {
    if let Some(code) = one_program::without_window() {
        return code;
    }
    match window() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            std::process::ExitCode::FAILURE
        }
    }
}

fn window() -> eframe::Result {
    #[cfg(target_os = "linux")]
    file_dialog::watch_log();
    let settings_path = argos_io::recovery::default_settings_path();
    let update_install = updater::Install::current(settings_path.as_deref());
    // A new version that did not draw its frame twice is replaced by the old copy, which then runs in its place.
    let mut update_start = None;
    if let Some(install) = &update_install {
        match updater::at_start(install, updater::own_build(), &updater::Real) {
            updater::Start::Continue(mark) => update_start = mark,
            updater::Start::Restored => {
                if std::process::Command::new(&install.exe).args(std::env::args_os().skip(1)).spawn().is_ok() {
                    return Ok(());
                }
            }
        }
    }
    let update_check_at_start = std::env::var_os("ARGOS_NO_UPDATE_CHECK").is_none()
        && update_install.as_ref().is_some_and(updater::Install::check_at_start);
    let mut startup = app::Startup {
        recovery_dir: argos_io::recovery::default_dir(),
        copy_dirs: safety_copies::default_folders(),
        settings_path,
        updates: true,
        update_install,
        update_check_at_start,
        update_start,
        recent_path: argos_io::recent::default_path(),
        format_clipboard_path: format_clip_ui::default_path(),
        custom_colors_path: custom_colors::default_path(),
        toolbars_path: toolbar::default_path(),
        themes_dir: argos_io::themes::default_dir(),
        import_filters_path: argos_io::recovery::default_settings_path()
            .map(|p| p.with_file_name("import-filters.json")),
        templates_dir: argos_io::user_templates::default_dir(),
        graph_themes_dir: argos_io::graph_themes::default_dir(),
        peak_themes_path: argos_io::peak_themes::default_path(),
        fit_functions_dir: argos_io::recovery::default_settings_path()
            .and_then(|p| p.parent().map(|d| d.join("fitfunc"))),
        mcp_dirs: Some(argos_io::recovery::run_dir_candidates()),
        ..Default::default()
    };
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--recovery-dir" => {
                startup.recovery_dir = args.next().map(PathBuf::from);
                startup.copy_dirs = startup.recovery_dir.as_deref().map(safety_copies::Folders::inside);
            }
            "--no-recovery" => {
                startup.recovery_dir = None;
                startup.copy_dirs = None;
            }
            "--screenshot" => startup.screenshot = args.next().map(PathBuf::from),
            "--show" => startup.show.extend(args.next()),
            "--themes-dir" => startup.themes_dir = args.next().map(PathBuf::from),
            "--no-themes" => startup.themes_dir = None,
            "--templates-dir" => startup.templates_dir = args.next().map(PathBuf::from),
            "--no-templates" => startup.templates_dir = None,
            "--graph-themes-dir" => startup.graph_themes_dir = args.next().map(PathBuf::from),
            "--mcp" => startup.mcp = true,
            _ => startup.paths.push(PathBuf::from(arg)),
        }
    }
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title(app::APP_NAME)
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([640.0, 400.0])
            .with_drag_and_drop(true)
            .with_app_id("argos")
            .with_icon(app_icon()),
        ..Default::default()
    };
    let result =
        eframe::run_native(app::APP_NAME, options, Box::new(|cc| Ok(Box::new(app::ArgosApp::new(cc, startup)))));
    updater::before_exit();
    result
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_embedded_icon_is_a_256_pixel_square_with_see_through_corners() {
        let icon = super::app_icon();
        assert_eq!((icon.width, icon.height), (256, 256));
        assert_eq!(icon.rgba.len(), 256 * 256 * 4);
        // The corner lies outside the rounded tile, the centre is on it.
        assert_eq!(icon.rgba[3], 0, "top-left corner is transparent");
        let centre = (128 * 256 + 128) * 4;
        assert_eq!(icon.rgba[centre + 3], 255, "the middle of the icon is opaque");
    }
}
