//! The Custom Format box of Column Properties and of the axis dialog (Origin's Custom Display):
//! a text of Origin's format strings, what it does with a sample value, or why it cannot be read.

use argos_core::format::{FormatCode, NumberFormat};
use argos_core::graph::TickFormat;
use eframe::egui;

const HINT: &str = "Origin's custom formats, for example\n\
    .2  *3  *5*  .2,  S.2  P*3  E*3  +.2\n\
    \"$\".2  *3 \"km\"\n\
    #.0%  # ##/##  # #/8  #/4 \"pi\"\n\
    ##+##  DMS  D MD3 NS  Dyyyy-MM-dd  THH:mm  %x";

/// The label and the text box of a two-column grid; returns the typed text's code or the reason.
fn entry(ui: &mut egui::Ui, text: &mut String) -> Result<FormatCode, String> {
    let label = ui.label("Custom Format");
    ui.add(egui::TextEdit::singleline(text).desired_width(160.0)).labelled_by(label.id).on_hover_text(HINT);
    ui.end_row();
    FormatCode::new(text)
}

fn refusal(ui: &mut egui::Ui, why: &str) {
    ui.label("");
    ui.colored_label(egui::Color32::from_rgb(170, 30, 30), format!("Not used: {why}."));
    ui.end_row();
}

/// The rows under Display of Column Properties: `format` takes every text that can be read.
pub(super) fn box_rows(ui: &mut egui::Ui, text: &mut String, format: &mut NumberFormat, sample: Option<f64>) {
    match entry(ui, text) {
        Ok(code) => {
            *format = NumberFormat::Custom(code);
            if let Some(v) = sample {
                ui.label("");
                ui.weak(format!("{v} shows as {}", code.format(v)));
                ui.end_row();
            }
        }
        Err(why) => refusal(ui, &why),
    }
}

/// The text being typed for an axis, kept while its box stays on screen.
#[derive(Clone, Default)]
struct Typed {
    text: String,
    code: String,
    pass: u64,
}

/// The rows under Display of the Tick Labels tab: the axis keeps the last format that could be read.
pub(super) fn axis_rows(ui: &mut egui::Ui, axis: &str, code: FormatCode, tick_format: &mut TickFormat) {
    let id = egui::Id::new(("axis_custom_format", axis));
    let pass = ui.ctx().cumulative_pass_nr();
    let mut typed: Typed = ui.data(|d| d.get_temp(id)).unwrap_or_default();
    if typed.code != code.as_str() || pass > typed.pass + 1 {
        typed.text = code.as_str().to_string();
    }
    let read = entry(ui, &mut typed.text);
    match read {
        Ok(new) => *tick_format = TickFormat::Custom(new),
        Err(why) => refusal(ui, &why),
    }
    typed.code = match *tick_format {
        TickFormat::Custom(c) => c.as_str().to_string(),
        _ => String::new(),
    };
    typed.pass = pass;
    ui.data_mut(|d| d.insert_temp(id, typed));
}
