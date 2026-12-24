//! Format > Layout Page... [F2] (T237): Origin's Plot Details window of a layout page, with its
//! three tabs and their controls in Origin's order (measured 2026-12-23, layout-page spec). The
//! page's width and height (in Origin's six units) and its colour can be set; what Argos cannot do
//! is shown greyed with Origin's defaults. OK and Apply set them as one undo step; the items keep
//! their places as fractions of the page.

use crate::buttons::PushButton as _;
use argos_core::{Color, Document, WindowId};
use eframe::egui;

pub enum Outcome {
    Open,
    Closed,
    Done,
}

/// The units the sizes are typed in, as in Origin's list.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Unit {
    Inch,
    Cm,
    Mm,
    /// A printer dot at Origin's 600 dpi (a new layout page is 6400 x 4800 of them).
    Pixel,
    Point,
    WindowsInch,
}

impl Unit {
    pub const ALL: [Unit; 6] = [Unit::Inch, Unit::Cm, Unit::Mm, Unit::Pixel, Unit::Point, Unit::WindowsInch];

    /// Points in one of this unit.
    pub fn points(self) -> f64 {
        match self {
            Unit::Inch | Unit::WindowsInch => 72.0,
            Unit::Cm => 72.0 / 2.54,
            Unit::Mm => 72.0 / 25.4,
            Unit::Pixel => 72.0 / 600.0,
            Unit::Point => 1.0,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Unit::Inch => "inch",
            Unit::Cm => "cm",
            Unit::Mm => "mm",
            Unit::Pixel => "pixel",
            Unit::Point => "point",
            Unit::WindowsInch => "Windows(inch)",
        }
    }
}

/// The window's tabs.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tab {
    Print,
    Miscellaneous,
    Display,
}

impl Tab {
    pub const ALL: [Tab; 3] = [Tab::Print, Tab::Miscellaneous, Tab::Display];

    pub fn label(self) -> &'static str {
        match self {
            Tab::Print => "Print/Dimensions",
            Tab::Miscellaneous => "Miscellaneous",
            Tab::Display => "Display",
        }
    }
}

/// The smallest and largest page side, in points (half an inch to 200 inches).
pub const SIDE_PT: (f64, f64) = (36.0, 14_400.0);

/// Sets the page size of `layout` to `width_pt` x `height_pt` and its colour to `background` as
/// one undo step.
pub fn set_page(
    doc: &mut Document,
    layout: WindowId,
    width_pt: f64,
    height_pt: f64,
    background: Color,
) -> Result<(), String> {
    for v in [width_pt, height_pt] {
        if !(v.is_finite() && (SIDE_PT.0..=SIDE_PT.1).contains(&v)) {
            return Err(format!("a page side must be between {} and {} points", SIDE_PT.0, SIDE_PT.1));
        }
    }
    let page = doc.project().layout(layout).ok_or("the layout page is gone")?;
    if (page.width_pt, page.height_pt, page.background) == (width_pt, height_pt, background) {
        return Ok(());
    }
    doc.edit("Layout page properties", |p| {
        let l = p.layout_mut(layout).ok_or("the layout page is gone")?;
        (l.width_pt, l.height_pt, l.background) = (width_pt, height_pt, background);
        Ok::<_, String>(())
    })
}

pub struct LayoutPageSetup {
    pub layout: WindowId,
    pub tab: Tab,
    pub unit: Unit,
    /// The size being edited, in points.
    pub width_pt: f64,
    pub height_pt: f64,
    pub background: Color,
    pub error: Option<String>,
}

/// A greyed check box showing Origin's default.
fn fixed_check(ui: &mut egui::Ui, on: bool, label: &str) {
    let mut on = on;
    ui.add_enabled(false, egui::Checkbox::new(&mut on, label)).on_disabled_hover_text(NOT_YET);
}

const NOT_YET: &str = "Not available in Argos yet";

/// A greyed combo box showing Origin's default.
fn fixed_combo(ui: &mut egui::Ui, id: &str, shown: &str) {
    ui.add_enabled_ui(false, |ui| {
        egui::ComboBox::from_id_salt(id).selected_text(shown).show_ui(ui, |_| {});
    })
    .response
    .on_disabled_hover_text(NOT_YET);
}

impl LayoutPageSetup {
    pub fn new(doc: &Document, layout: WindowId) -> Option<Self> {
        let page = doc.project().layout(layout)?;
        Some(LayoutPageSetup {
            layout,
            tab: Tab::Print,
            unit: Unit::Inch,
            width_pt: page.width_pt,
            height_pt: page.height_pt,
            background: page.background,
            error: None,
        })
    }

    fn print_tab(&mut self, ui: &mut egui::Ui) {
        ui.group(|ui| {
            ui.label("Dimensions");
            egui::Grid::new("layout_page_dimensions").num_columns(4).show(ui, |ui| {
                let per = self.unit.points();
                let speed = if self.unit == Unit::Pixel || self.unit == Unit::Point { 1.0 } else { 0.05 };
                for (row, (label, v)) in
                    [("Width", &mut self.width_pt), ("Height", &mut self.height_pt)].into_iter().enumerate()
                {
                    ui.label(label);
                    let mut shown = *v / per;
                    let range = (SIDE_PT.0 / per)..=(SIDE_PT.1 / per);
                    if ui.add(egui::DragValue::new(&mut shown).speed(speed).range(range).max_decimals(2)).changed() {
                        *v = shown * per;
                    }
                    if row == 0 {
                        ui.label("Units");
                        egui::ComboBox::from_id_salt("layout_page_setup_unit")
                            .selected_text(self.unit.label())
                            .show_ui(ui, |ui| {
                                for u in Unit::ALL {
                                    ui.selectable_value(&mut self.unit, u, u.label());
                                }
                            });
                    }
                    ui.end_row();
                }
            });
        });
        ui.group(|ui| {
            ui.label("Use printer default dimensions when printing");
            fixed_check(ui, true, "Width");
            fixed_check(ui, true, "Height");
        });
        fixed_check(ui, false, "Print Cropmarks");
        fixed_check(ui, true, "Keep Aspect Ratio in Full Screen View");
    }

    fn miscellaneous_tab(ui: &mut egui::Ui) {
        ui.group(|ui| {
            ui.label("Performance");
            ui.horizontal(|ui| {
                ui.label("View Mode");
                fixed_combo(ui, "layout_page_view_mode", "Page View");
            });
            ui.horizontal(|ui| {
                ui.label("Percent of page uncovered to redraw page");
                let mut percent = 30;
                ui.add_enabled(false, egui::DragValue::new(&mut percent)).on_disabled_hover_text(NOT_YET);
            });
        });
        ui.group(|ui| {
            ui.label("Drawing order");
            ui.add_enabled(false, egui::RadioButton::new(true, "Draw all layers as a single composite"))
                .on_disabled_hover_text(NOT_YET);
            ui.add_enabled(false, egui::RadioButton::new(false, "Draw layer by layer")).on_disabled_hover_text(NOT_YET);
        });
        fixed_check(ui, false, "Auto Color of Label Follows Symbol");
        ui.horizontal(|ui| {
            ui.label("Match Modifiers by (for template and copy format)");
            fixed_combo(ui, "layout_page_match", "<Offset>");
        });
        ui.label("Modifiers control plot properties using values from other columns and matrices.");
    }

    fn display_tab(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label("Color");
            crate::dialogs::graph_props::color_button(ui, &mut self.background);
        });
        ui.group(|ui| {
            ui.label("Gradient Fill");
            for (label, shown) in [("Mode", "None"), ("Color", "Black"), ("Direction", "Top Bottom")] {
                ui.horizontal(|ui| {
                    ui.label(label);
                    fixed_combo(ui, &format!("layout_page_gradient_{label}"), shown);
                });
            }
        });
        fixed_check(ui, false, "Use Master Items");
        ui.label(
            "Master Items are used to provide common background images for output.\n\
             When enabled, you may also separately control the viewing of Master Items on screen by \
             toggling from the menu: 'View | Show | Master Items on Screen'.",
        );
    }

    pub fn show(&mut self, ctx: &egui::Context, doc: &mut Document) -> Outcome {
        if doc.project().layout(self.layout).is_none() || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            return Outcome::Closed;
        }
        let mut open = true;
        let (mut ok, mut cancel, mut apply) = (false, false, false);
        egui::Window::new("Plot Details - Page Properties")
            .id(egui::Id::new("layout_page_setup"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.set_width(420.0);
                ui.horizontal(|ui| {
                    for tab in Tab::ALL {
                        ui.selectable_value(&mut self.tab, tab, tab.label());
                    }
                });
                ui.separator();
                match self.tab {
                    Tab::Print => self.print_tab(ui),
                    Tab::Miscellaneous => Self::miscellaneous_tab(ui),
                    Tab::Display => self.display_tab(ui),
                }
                if let Some(e) = &self.error {
                    ui.colored_label(egui::Color32::RED, e);
                }
                ui.separator();
                ui.horizontal(|ui| {
                    ok = ui.push_button("OK").clicked();
                    cancel = ui.push_button("Cancel").clicked();
                    apply = ui.push_button("Apply").clicked();
                });
            });
        if !open || cancel {
            return Outcome::Closed;
        }
        if ok || apply {
            return match set_page(doc, self.layout, self.width_pt, self.height_pt, self.background) {
                Ok(()) if ok => Outcome::Done,
                Ok(()) => {
                    self.error = None;
                    Outcome::Open
                }
                Err(e) => {
                    self.error = Some(e);
                    Outcome::Open
                }
            };
        }
        Outcome::Open
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Origin's Width and Height for a new layout page in each unit (measured 2026-12-23, two
    /// decimals shown).
    #[test]
    fn a_new_page_reads_in_each_unit_as_in_origin() {
        let mut p = argos_core::Project::new();
        let id = p.add_layout();
        let mut doc = Document::new(p);
        let d = LayoutPageSetup::new(&doc, id).unwrap();
        let cases = [
            (Unit::Inch, "10.67", "8.00"),
            (Unit::Cm, "27.09", "20.32"),
            (Unit::Mm, "270.93", "203.20"),
            (Unit::Pixel, "6400.00", "4800.00"),
            (Unit::WindowsInch, "10.67", "8.00"),
        ];
        for (unit, w, h) in cases {
            let shown = |v: f64| format!("{:.2}", v / unit.points());
            assert_eq!((shown(d.width_pt).as_str(), shown(d.height_pt).as_str()), (w, h), "{}", unit.label());
        }
        assert!(set_page(&mut doc, id, 10.0, 600.0, Color::WHITE).is_err(), "too small");
        let cream = Color::rgb(255, 250, 220);
        set_page(&mut doc, id, 595.28, 841.89, cream).unwrap();
        assert_eq!(doc.undo_label(), Some("Layout page properties"));
        let l = doc.project().layout(id).unwrap();
        assert_eq!((l.width_pt, l.height_pt, l.background), (595.28, 841.89, cream));
    }
}
