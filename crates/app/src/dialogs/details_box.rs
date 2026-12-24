//! Controls of Plot Details for the form of box charts (T783; graphing spec 14.36): the ranges and shapes on the Box
//! tab, and the Percentile, Outliers and Connect Lines tabs. The form is the same for every box chart of the layer.

use argos_core::Color;
use argos_core::box_form::*;
use argos_core::graph::*;
use eframe::egui::{self, DragValue};

use super::details_look::optional_color;
use super::graph_props::{dash_ui, grid, group_box, symbol_name};

/// Which part of the form a tab shows.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum FormPart {
    Box,
    Width,
    Percentiles,
    Outliers,
    Connect,
}

/// Shows one part of the form of the box chart `p` and gives a changed form to every box chart of the layer.
pub fn form_ui(ui: &mut egui::Ui, layer: &mut Layer, p: usize, part: FormPart) {
    let color = layer.plots[p].symbol.color;
    let grouped = layer.plots[p].indexed.is_some();
    let mut form = layer.plots[p].decor.boxes.form.clone();
    match part {
        FormPart::Box => box_part(ui, &mut form),
        FormPart::Width => width_part(ui, &mut form),
        FormPart::Percentiles => percentile_part(ui, &mut form, color),
        FormPart::Outliers => outlier_part(ui, &mut form, color),
        FormPart::Connect => connect_part(ui, &mut form, color, grouped),
    }
    ui.weak("The same for every box chart of the layer.");
    if form != layer.plots[p].decor.boxes.form {
        set_form(layer, &form);
    }
}

/// A list with its name in the row of a grid.
fn choice<T: Copy + PartialEq>(
    ui: &mut egui::Ui,
    name: &str,
    value: &mut T,
    all: &[T],
    text: impl Fn(T) -> &'static str,
) {
    let label = ui.label(name);
    egui::ComboBox::from_id_salt(("box_form", name))
        .selected_text(text(*value))
        .height(420.0)
        .show_ui(ui, |ui| {
            for &v in all {
                ui.selectable_value(value, v, text(v));
            }
        })
        .response
        .labelled_by(label.id);
    ui.end_row();
}

fn number(ui: &mut egui::Ui, name: &str, value: &mut f64, range: std::ops::RangeInclusive<f64>, suffix: &str) {
    let label = ui.label(name);
    ui.add(DragValue::new(value).range(range).speed(0.05).suffix(suffix)).labelled_by(label.id);
    ui.end_row();
}

/// The kind of a range and the settings that the kind has.
fn range_rows(ui: &mut egui::Ui, name: &str, range: &mut BoxRange, all: &[RangeKind]) {
    let mut kind = range.kind;
    choice(ui, &format!("{name} Range"), &mut kind, all, RangeKind::label);
    range.set_kind(kind);
    if kind.has_coef() {
        number(ui, &format!("{name} Coef"), &mut range.coef, 0.0..=1e9, "");
    }
    if kind == RangeKind::Custom {
        number(ui, &format!("{name} P"), &mut range.p, 0.0..=100.0, "");
    }
    if kind.has_level() {
        number(ui, &format!("{name} Probability (%)"), &mut range.level, 0.1..=99.99, "");
    }
}

fn direction_row(ui: &mut egui::Ui, name: &str, direction: &mut ErrorDirection) {
    let all = [ErrorDirection::Both, ErrorDirection::Plus, ErrorDirection::Minus];
    choice(ui, name, direction, &all, |d| match d {
        ErrorDirection::Both => "Both",
        ErrorDirection::Plus => "Plus",
        ErrorDirection::Minus => "Minus",
    });
}

fn box_part(ui: &mut egui::Ui, form: &mut BoxForm) {
    let mut bars = form.bar.is_some();
    grid(ui, "box_type", |ui| {
        choice(ui, "Type", &mut bars, &[false, true], |bars| if bars { "Bar" } else { "Box" });
    });
    if bars != form.bar.is_some() {
        form.bar = bars.then(BoxBar::default);
    }
    if let Some(bar) = &mut form.bar {
        group_box(ui, "Bar", |ui| {
            grid(ui, "box_bar", |ui| choice(ui, "Represent", &mut bar.value, &BarValue::ALL, BarValue::label));
        });
        group_box(ui, "Error Bar", |ui| {
            ui.add_enabled_ui(bar.value.is_location(), |ui| {
                grid(ui, "box_error", |ui| {
                    range_rows(ui, "Error Bar", &mut bar.error, &RangeKind::ERROR);
                    direction_row(ui, "Direction", &mut bar.direction);
                });
                ui.checkbox(&mut bar.outliers, "Outliers").on_hover_text("The values outside the error bar");
            });
            if !bar.value.is_location() {
                ui.weak("N, a sum, an SD or an SE is not on the scale of the data and has no error bar.");
            }
        });
    } else {
        group_box(ui, "Box", |ui| {
            grid(ui, "box_box", |ui| {
                choice(ui, "Style", &mut form.style, &BoxStyle::ALL, BoxStyle::label);
                if form.style.has_range() {
                    range_rows(ui, "Box", &mut form.range, &RangeKind::BOX);
                }
            });
            let line = |ui: &mut egui::Ui| ui.checkbox(&mut form.median_line, "Median Line");
            ui.add_enabled_ui(form.style != BoxStyle::Notched, line)
                .response
                .on_hover_text("The notches of a notched box point at the median");
            ui.checkbox(&mut form.mean_line, "Mean Line");
        });
        group_box(ui, "Whisker", |ui| {
            grid(ui, "box_whisker", |ui| {
                range_rows(ui, "Whisker", &mut form.whisker, &RangeKind::WHISKER);
                if form.style == BoxStyle::NoBox {
                    direction_row(ui, "Direction", &mut form.direction);
                }
            });
            let at_data = matches!(form.whisker.kind, RangeKind::Outlier | RangeKind::MinMax);
            ui.add_enabled(at_data, egui::Checkbox::new(&mut form.end_marks, "Crosses at the Whisker Ends"));
        });
    }
}

fn width_part(ui: &mut egui::Ui, form: &mut BoxForm) {
    group_box(ui, "Width", |ui| {
        let mut by_size = form.width_by_size.is_some();
        if ui.checkbox(&mut by_size, "Width by Sample Size").changed() {
            form.width_by_size = by_size.then(SizeWidth::default);
        }
        if let Some(size) = &mut form.width_by_size {
            let mut automatic = size.factor.is_none();
            if ui
                .checkbox(&mut automatic, "Automatic Scaling Factor")
                .on_hover_text("The box with the most values has the full width")
                .changed()
            {
                size.factor = (!automatic).then_some(1.0);
            }
            if let Some(f) = &mut size.factor {
                grid(ui, "box_factor", |ui| number(ui, "Percent per Value", f, 0.0..=100.0, " %"));
            }
        } else {
            grid(ui, "box_width", |ui| number(ui, "Width (%)", &mut form.width_pct, 0.0..=100.0, " %"));
        }
        let mut own = form.caps_pct.is_some();
        if ui.checkbox(&mut own, "Own Caps Length").changed() {
            form.caps_pct = own.then_some(50.0);
        }
        if let Some(caps) = &mut form.caps_pct {
            grid(ui, "box_caps", |ui| number(ui, "Caps Length (%)", caps, 0.0..=100.0, " %"));
        }
    });
}

/// Every shape but the row numbers and letters.
fn shapes() -> impl Iterator<Item = SymbolShape> {
    SymbolShape::ORIGIN.iter().map(|(_, s)| *s).filter(|s| !s.is_text())
}

fn shape_list(ui: &mut egui::Ui, name: &str, shape: &mut SymbolShape) -> egui::Response {
    egui::ComboBox::from_id_salt(("box_shape", name))
        .selected_text(symbol_name(*shape))
        .show_ui(ui, |ui| {
            for s in shapes() {
                ui.selectable_value(shape, s, symbol_name(s));
            }
        })
        .response
}

/// A symbol that can be switched on; it starts as `start`.
fn optional_shape(ui: &mut egui::Ui, name: &str, shape: &mut Option<SymbolShape>, start: SymbolShape) {
    let mut on = shape.is_some();
    if ui.checkbox(&mut on, name).changed() {
        *shape = on.then_some(start);
    }
    match shape {
        Some(s) => {
            shape_list(ui, name, s);
        }
        None => {
            ui.label("");
        }
    }
    ui.end_row();
}

fn percentile_part(ui: &mut egui::Ui, form: &mut BoxForm, color: Color) {
    if form.bar.is_some() {
        ui.weak("Bars have no symbols at percentiles.");
        return;
    }
    let marks = &mut form.marks;
    grid(ui, "box_marks", |ui| {
        optional_shape(ui, "Max", &mut marks.max, SymbolShape::HBar);
        optional_shape(ui, "99%", &mut marks.p99, SymbolShape::Cross);
        ui.checkbox(&mut form.mean_symbol, "Mean").on_hover_text("Its symbol is chosen on the Box tab");
        ui.label("");
        ui.end_row();
        optional_shape(ui, "Median", &mut marks.median, SymbolShape::Circle);
        optional_shape(ui, "1%", &mut marks.p1, SymbolShape::Cross);
        optional_shape(ui, "Min", &mut marks.min, SymbolShape::HBar);
        optional_shape(ui, "Custom Percentiles at <P, 100-P>", &mut marks.custom, SymbolShape::FivePointStar);
        if marks.custom.is_some() {
            number(ui, "P", &mut marks.custom_p, 0.0..=100.0, "");
        }
        number(ui, "Size", &mut marks.size_pt, 0.5..=60.0, " pt");
    });
    ui.checkbox(&mut marks.filled, "Filled");
    optional_color(ui, &mut marks.color, "Own Color", color);
}

fn outlier_part(ui: &mut egui::Ui, form: &mut BoxForm, color: Color) {
    if let Some(bar) = &mut form.bar {
        ui.checkbox(&mut bar.outliers, "Outliers").on_hover_text("The values outside the error bar");
    } else {
        ui.checkbox(&mut form.outliers.show, "Outliers").on_hover_text("The values outside the whiskers");
    }
    let look = &mut form.outliers;
    grid(ui, "box_outliers", |ui| {
        let label = ui.label("Shape");
        shape_list(ui, "Shape", &mut look.shape).labelled_by(label.id);
        ui.end_row();
        number(ui, "Size", &mut look.size_pt, 0.5..=60.0, " pt");
    });
    ui.checkbox(&mut look.filled, "Filled");
    optional_color(ui, &mut look.color, "Own Color", color);
    group_box(ui, "Extreme Values", |ui| {
        grid(ui, "box_extreme", |ui| optional_shape(ui, "Own Shape", &mut look.extreme_shape, SymbolShape::Star));
        optional_color(ui, &mut look.extreme_color, "Color of the Extreme Values", look.color.unwrap_or(color));
        ui.weak("More than 3 interquartile ranges below the first or above the third quartile.");
    });
}

fn connect_line(ui: &mut egui::Ui, name: &str, line: &mut Option<ConnectLine>, color: Color) {
    let mut on = line.is_some();
    if ui.checkbox(&mut on, name).changed() {
        *line = on.then(ConnectLine::default);
    }
    if let Some(line) = line {
        ui.indent(name, |ui| {
            grid(ui, name, |ui| {
                ui.label("Line Style");
                dash_ui(ui, &format!("{name} dash"), &mut line.dash);
                ui.end_row();
                number(ui, "Line Width", &mut line.width_pt, 0.1..=20.0, " pt");
            });
            optional_color(ui, &mut line.color, "Own Color", color);
        });
    }
}

fn connect_part(ui: &mut egui::Ui, form: &mut BoxForm, color: Color, grouped: bool) {
    let connect = &mut form.connect;
    connect_line(ui, "Connect Mean", &mut connect.mean, color);
    connect_line(ui, "Connect Median", &mut connect.median, color);
    connect_line(ui, "Connect Percentiles", &mut connect.percentiles, color);
    if connect.percentiles.is_some() {
        percentile_list(ui, &mut connect.at);
    }
    if grouped {
        ui.checkbox(&mut connect.within_subgroup, "Connect within Subgroup");
    }
}

/// The percentiles as text with spaces between them; what cannot be read is kept in the box while it is edited.
fn percentile_list(ui: &mut egui::Ui, at: &mut Vec<f64>) {
    let id = ui.id().with("box_connect_percentiles");
    let shown = at.iter().map(f64::to_string).collect::<Vec<_>>().join(" ");
    let mut text = ui.data(|d| d.get_temp::<String>(id)).unwrap_or(shown);
    ui.horizontal(|ui| {
        let label = ui.label("Percentiles (%)");
        let edit = ui.add(egui::TextEdit::singleline(&mut text).desired_width(140.0)).labelled_by(label.id);
        if edit.changed() {
            ui.data_mut(|d| d.insert_temp(id, text.clone()));
        } else if !edit.has_focus() {
            ui.data_mut(|d| d.remove::<String>(id));
        }
    });
    match ConnectLines::parse_percentiles(&text) {
        Ok(list) => *at = list,
        Err(e) => {
            ui.colored_label(ui.visuals().error_fg_color, e);
        }
    }
}
