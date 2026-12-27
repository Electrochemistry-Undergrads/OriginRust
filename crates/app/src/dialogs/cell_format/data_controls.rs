//! The controls of Origin's Format Cells that concern data cells only, in Origin's order (T59):
//! Rich Text, Allow Enter, Wrap Text, Float, Disable Editing, Ellipsis, Dynamic Merge, and the
//! numeric Format, Display and Digits.

use argos_core::cellformat::Ellipsis;
use argos_core::format::NumberFormat;
use eframe::egui;

const DISPLAYS: [&str; 4] = ["Decimal:1000", "Scientific:1E3", "Engineering:1K", "Decimal:1,000"];
/// The place of a custom format after the displays of the list.
const CUSTOM: usize = DISPLAYS.len();
const DIGITS: [&str; 3] = ["Default Decimal Digits", "Set Decimal Places=", "Significant Digits="];
const ELLIPSES: [(Ellipsis, &str); 3] = [(Ellipsis::None, "None"), (Ellipsis::Dots, "..."), (Ellipsis::Hashes, "###")];

/// Display, Digits and the number of digits that stand for a number format; `None` is what a cell
/// without its own format shows.
fn parts(format: Option<NumberFormat>) -> (usize, usize, u8) {
    match format {
        Some(NumberFormat::Decimal(d)) => (0, 1, d),
        Some(NumberFormat::Significant(d)) => (0, 2, d),
        Some(NumberFormat::ScientificAuto) => (1, 0, 3),
        Some(NumberFormat::Scientific(d)) => (1, 1, d),
        Some(NumberFormat::EngineeringAuto) => (2, 0, 3),
        Some(NumberFormat::Engineering(d) | NumberFormat::EngineeringSi(d)) => (2, 1, d),
        Some(NumberFormat::EngineeringSig(d)) => (2, 2, d),
        Some(NumberFormat::DecimalGrouped(d)) => (3, 1, d),
        // A custom format of an imported cell is none of the four displays.
        Some(NumberFormat::Custom(_)) => (CUSTOM, 0, 3),
        _ => (0, 0, 3),
    }
}

fn number_format(display: usize, digits: usize, n: u8) -> NumberFormat {
    match (display, digits) {
        (0, 1) => NumberFormat::Decimal(n),
        (0, 2) => NumberFormat::Significant(n.max(1)),
        (1, 0) => NumberFormat::ScientificAuto,
        (1, 1) => NumberFormat::Scientific(n),
        (1, 2) => NumberFormat::Scientific(n.max(1) - 1),
        (2, 0) => NumberFormat::EngineeringAuto,
        (2, 1) => NumberFormat::EngineeringSi(n),
        (2, 2) => NumberFormat::EngineeringSig(n.max(1)),
        // Argos groups thousands only with a set number of places.
        (3, _) => NumberFormat::DecimalGrouped(n),
        _ => NumberFormat::General,
    }
}

/// Rich Text to Dynamic Merge. A label cell takes none of them.
pub(super) fn text_controls(
    ui: &mut egui::Ui,
    data: bool,
    rich_text: &mut bool,
    float: &mut bool,
    read_only: &mut bool,
    ellipsis: &mut Ellipsis,
) {
    ui.label("");
    ui.add_enabled(data, egui::Checkbox::new(rich_text, "Rich Text"));
    ui.end_row();
    if *rich_text {
        ui.label("");
        ui.label("Wrap Text, Float and Ellipsis are ignored for Rich Text.");
        ui.end_row();
    }
    ui.label("");
    ui.add_enabled(false, egui::Checkbox::new(&mut false, "Allow Enter"))
        .on_disabled_hover_text("Argos enters one line in a cell.");
    ui.end_row();
    ui.label("");
    ui.add_enabled(false, egui::Checkbox::new(&mut false, "Wrap Text"))
        .on_disabled_hover_text("Use Format > Set Data Style > Wrap Text.");
    ui.end_row();
    ui.label("");
    ui.add_enabled(data, egui::Checkbox::new(float, "Float"));
    ui.end_row();
    ui.label("");
    ui.add_enabled(data, egui::Checkbox::new(read_only, "Disable Editing"));
    ui.end_row();
    ui.label("Ellipsis");
    ui.add_enabled_ui(data, |ui| {
        let shown = ELLIPSES.iter().find(|(e, _)| e == ellipsis).map_or("###", |(_, name)| name);
        let combo = egui::ComboBox::from_id_salt("cell_format_ellipsis").selected_text(shown).show_ui(ui, |ui| {
            for (value, name) in ELLIPSES {
                ui.selectable_value(ellipsis, value, name);
            }
        });
        combo.response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::ComboBox, data, "Ellipsis"));
    });
    ui.end_row();
    ui.label("Dynamic Merge");
    ui.add_enabled_ui(false, |ui| {
        egui::ComboBox::from_id_salt("cell_format_merge").selected_text("None").show_ui(ui, |_| {});
    });
    ui.end_row();
}

/// Display, Digits and the number of digits as they were picked in the open window.
pub(super) type Picked = Option<(usize, usize, u8)>;

/// Format, Display and Digits. The choice is stored only once one of them is changed.
pub(super) fn number_controls(ui: &mut egui::Ui, format: &mut Option<NumberFormat>, picked: &mut Picked) {
    ui.label("Format");
    ui.add_enabled_ui(false, |ui| {
        egui::ComboBox::from_id_salt("cell_format_kind").selected_text("Text & Numeric").show_ui(ui, |_| {});
    });
    ui.end_row();
    // Two choices may give one format (Scientific with n significant digits is n - 1 places), so
    // what was picked is shown for as long as it stands for the format.
    let stands = |&(display, digits, n): &(usize, usize, u8)| *format == Some(number_format(display, digits, n));
    let (mut display, mut digits, mut n) = picked.filter(stands).unwrap_or_else(|| parts(*format));
    let before = (display, digits, n);
    ui.label("Display");
    let shown = match *format {
        Some(NumberFormat::Custom(code)) => format!("Custom: {}", code.as_str()),
        _ => DISPLAYS.get(display).copied().unwrap_or_default().to_string(),
    };
    let combo = egui::ComboBox::from_id_salt("cell_format_display").selected_text(shown).show_ui(ui, |ui| {
        for (i, name) in DISPLAYS.iter().enumerate() {
            ui.selectable_value(&mut display, i, *name);
        }
    });
    combo.response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::ComboBox, true, "Display"));
    ui.end_row();
    if display == 3 {
        digits = 1;
    }
    if display == CUSTOM {
        return;
    }
    ui.label("Digits");
    let combo = egui::ComboBox::from_id_salt("cell_format_digits").selected_text(DIGITS[digits]).show_ui(ui, |ui| {
        for (i, name) in DIGITS.iter().enumerate() {
            ui.add_enabled_ui(display != 3 || i == 1, |ui| ui.selectable_value(&mut digits, i, *name));
        }
    });
    combo.response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::ComboBox, true, "Digits"));
    ui.end_row();
    if digits != 0 {
        ui.label("");
        let response = ui.add(egui::DragValue::new(&mut n).range(0..=15));
        response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::DragValue, true, "Number of digits"));
        ui.end_row();
    }
    if (display, digits, n) != before {
        *picked = Some((display, digits, n));
        *format = Some(number_format(display, digits, n));
    }
}
