//! The Find X/Y window of the Quick Fit and Quick Sigmoidal Fit gadgets (T779): the two tables of the Fit window,
//! written as sheets for the curve the gadget shows for the rows in its range.

use crate::dialogs::fit::{FindGroup, find_groups_ui};
use crate::dialogs::frame::{DialogButton, button_row};
use argos_core::WindowId;
use eframe::egui::{self, RichText};

/// What the window remembers: the gadget's graph, the fitted function and the two tables.
pub struct GadgetFind {
    pub graph: WindowId,
    /// The fitted function's name, as the window shows it.
    pub name: String,
    /// A straight line, which meets a Y once.
    pub line: bool,
    pub find_x: FindGroup,
    pub find_y: FindGroup,
    /// What the last OK refused; the window stays open with it.
    pub problem: Option<String>,
}

impl GadgetFind {
    /// The window for `name`, with both tables ticked: this window has no other purpose.
    pub fn new(graph: WindowId, name: String, line: bool) -> Self {
        let (mut find_x, mut find_y) = (FindGroup::new(true), FindGroup::new(false));
        find_x.on = true;
        find_y.on = true;
        GadgetFind { graph, name, line, find_x, find_y, problem: None }
    }
}

/// Draws the window. Returns the button pressed, if any, and whether the window is still open.
pub fn show(ctx: &egui::Context, find: &mut GadgetFind) -> (Option<DialogButton>, bool) {
    let mut open = true;
    let mut done = None;
    egui::Window::new("Find X/Y")
        .id(egui::Id::new("gadget_find_xy"))
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .show(ctx, |ui| {
            ui.label(format!("Fitted curve: {}", find.name));
            ui.add_space(4.0);
            find_groups_ui(ui, [&mut find.find_x, &mut find.find_y], find.line, true);
            ui.weak("The sheets keep this curve: moving the gadget's range later does not change them.");
            if let Some(p) = &find.problem {
                ui.label(RichText::new(p).color(egui::Color32::RED));
            }
            ui.add_space(6.0);
            done = button_row(ui, false);
        });
    (done, open)
}
