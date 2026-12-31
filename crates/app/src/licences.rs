//! Help > About > Licences: the licence texts of Argos and of the libraries in it. The file is written by
//! `tools/third-party-licenses.py`; `build.rs` puts it in the build (a release names it in ARGOS_LICENSES).

use eframe::egui::{self, RichText};
use std::sync::OnceLock;

const TEXT: &str = include_str!(concat!(env!("OUT_DIR"), "/third-party-licenses.txt"));

/// The lines of the file, split once: the file can be over a megabyte and the window draws only the rows in view.
fn lines() -> &'static [&'static str] {
    static LINES: OnceLock<Vec<&'static str>> = OnceLock::new();
    LINES.get_or_init(|| TEXT.lines().collect())
}

/// The window with the texts. Its title bar closes it, which sets `open` to false.
pub fn show(ctx: &egui::Context, open: &mut bool) {
    egui::Window::new("Licences").open(open).collapsible(false).default_size([720.0, 480.0]).show(ctx, |ui| {
        let lines = lines();
        // Long lines are not wrapped: every row has the same height, which show_rows needs to find the rows in view.
        let row = ui.text_style_height(&egui::TextStyle::Monospace);
        egui::ScrollArea::both().auto_shrink([false, false]).show_rows(ui, row, lines.len(), |ui, range| {
            for line in &lines[range] {
                ui.add(egui::Label::new(RichText::new(*line).monospace()).extend());
            }
        });
    });
}
