//! Send Graphs to PowerPoint... (T232): which graphs go into the presentation. The window only asks;
//! the app picks the file and writes it (`argos_io::pptx`). Rules: `docs/spec/graphing.md` 17.11.

use crate::buttons::PushButton as _;
use argos_core::WindowId;
use eframe::egui;

/// What the window asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SendPptOutcome {
    Open,
    Closed,
    /// Write these graphs, one slide (or page) each, in this order; `word` for a .docx (T242).
    Send {
        graphs: Vec<WindowId>,
        word: bool,
    },
}

/// The window of the graph page's Send Graphs to PowerPoint....
pub struct SendPptDialog {
    /// The graphs of the first choice: the active graph, or the graphs of a folder (T232), in project order.
    first: Vec<WindowId>,
    /// The text of the first choice's radio button.
    first_label: String,
    /// Every graph of the project, in project order.
    all: Vec<WindowId>,
    /// All graphs of the project rather than the active one.
    pub all_graphs: bool,
    /// Write a Word document (.docx, a graph per page) instead of a presentation (T242).
    pub word: bool,
}

impl SendPptDialog {
    pub fn new(active: (WindowId, String), all: Vec<WindowId>) -> Self {
        let first_label = format!("Active graph ({})", active.1);
        SendPptDialog { first: vec![active.0], first_label, all, all_graphs: false, word: false }
    }

    /// Send Graphs to PowerPoint... from a Project Explorer folder (T232): the folder's own graphs (not those of its
    /// subfolders), in project order, are the first choice; `all` is every graph of the project.
    pub fn for_folder(name: &str, graphs: Vec<WindowId>, all: Vec<WindowId>) -> Self {
        let first_label = format!("Graphs in the folder {name} ({})", graphs.len());
        SendPptDialog { first: graphs, first_label, all, all_graphs: false, word: false }
    }

    /// The graphs that OK sends.
    pub fn chosen(&self) -> Vec<WindowId> {
        if self.all_graphs { self.all.clone() } else { self.first.clone() }
    }

    pub fn show(&mut self, ctx: &egui::Context) -> SendPptOutcome {
        let mut outcome = SendPptOutcome::Open;
        let mut open = true;
        egui::Window::new("Send Graphs to PowerPoint")
            .id(egui::Id::new("send_graphs_to_powerpoint"))
            .collapsible(false)
            .resizable(false)
            .open(&mut open)
            .show(ctx, |ui| {
                ui.radio_value(&mut self.all_graphs, false, self.first_label.as_str());
                ui.radio_value(&mut self.all_graphs, true, format!("All graphs in the project ({})", self.all.len()));
                ui.separator();
                ui.radio_value(&mut self.word, false, "PowerPoint (.pptx)");
                ui.radio_value(&mut self.word, true, "Word (.docx)");
                ui.weak(if self.word {
                    "Argos writes a Word document (.docx): one graph per page, the graph as a picture made \
                     to fit the text width, with its name under it."
                } else {
                    "Argos writes a PowerPoint file (.pptx): one slide per graph, the graph as a picture \
                     made to fit the slide."
                });
                ui.horizontal(|ui| {
                    if ui.push_button("OK").clicked() {
                        outcome = SendPptOutcome::Send { graphs: self.chosen(), word: self.word };
                    }
                    if ui.push_button("Cancel").clicked() {
                        outcome = SendPptOutcome::Closed;
                    }
                });
                if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    outcome = SendPptOutcome::Closed;
                }
            });
        if !open {
            outcome = SendPptOutcome::Closed;
        }
        outcome
    }
}
