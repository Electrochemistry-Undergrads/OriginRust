//! Column > Fill Column With > A set of Numbers..., A set of Date/Time values... and Arbitrary set of
//! Text&Numeric values... (T74): one window with the controls of Origin's `patternN`, `patternD` and
//! `patternT`, in Origin's order with its labels and defaults (measured 2026-12-12). The fill itself is
//! `Project::fill_pattern`; rules in `docs/spec/workbook-model.md`, "Fill Column With patterns".

use super::frame::{description_row, dialog_theme_row};
use crate::buttons::{PushButton as _, push};
use argos_core::ColumnId;
use argos_core::datetime::{self, DatePattern, TimePattern};
use argos_core::fill_pattern::{DateUnit, FillMode, FillPattern};
use argos_core::format::NumberFormat;
use eframe::egui::{self, Color32, RichText};

/// Which of the three items opened the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FillKind {
    Numbers,
    Dates,
    Text,
}

impl FillKind {
    /// The window's title, as Origin's X-Function windows are named: "<description>: <function>".
    pub fn title(self) -> &'static str {
        match self {
            FillKind::Numbers => "A set of Numbers: patternN",
            FillKind::Dates => "A set of Date/Time Values: patternD",
            FillKind::Text => "Arbitrary set of Text&Numeric Values: patternT",
        }
    }

    /// The Description row.
    fn description(self) -> &'static str {
        match self {
            FillKind::Numbers => "Set column value for the selected column with numeric patterned data",
            FillKind::Dates => "Set column value for the selected column with date/time patterned data",
            FillKind::Text => "Set column value for the selected column with arbitrary strings patterned data",
        }
    }
}

pub enum FillOutcome {
    Open,
    Closed,
    Fill(Vec<ColumnId>, FillPattern),
}

/// The fixed hint under the text box of the text window.
const TEXT_HINT: &str = r#"Use whitespace as separator, eg. Boston "New York" Chicago"#;

/// What the Total Number of Whole Set shows for an empty text box (Origin's default of the set size).
const EMPTY_TEXT_TOTAL: usize = 10;

/// One item of the Display list: its label and the column format it stands for (None where Argos
/// has no such format: the greyed items).
struct Display {
    label: String,
    format: Option<NumberFormat>,
}

/// Today's date as a date number (days, Origin's system) and now as a fraction of a day, both in
/// local time, from the system clock.
fn now() -> f64 {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64());
    (secs + argos_core::localtime::local_utc_offset_seconds() as f64) / 86_400.0 + datetime::UNIX_EPOCH_VALUE
}

/// The Display list of a date fill: Origin's 22 items, in its order. Items that show today's date
/// carry today's date as Origin does.
fn date_displays(today: f64) -> Vec<Display> {
    use DatePattern as D;
    use TimePattern as T;
    let date = |p: D| datetime::format_date(today, p);
    let item = |label: String, format: Option<NumberFormat>| Display { label, format };
    let mdy = date(D::Mdy);
    let dt = |d: D, t: T| Some(NumberFormat::DateTime(d, t));
    vec![
        item(mdy.clone(), Some(NumberFormat::Date(D::Mdy))),
        item(date(D::LongDate), Some(NumberFormat::Date(D::LongDate))),
        item(date(D::MonthDay), Some(NumberFormat::Date(D::MonthDay))),
        item(date(D::MonthDayNum), Some(NumberFormat::Date(D::MonthDayNum))),
        item(date(D::DayOnly), Some(NumberFormat::Date(D::DayOnly))),
        item(date(D::WeekdayShort), Some(NumberFormat::Date(D::WeekdayShort))),
        item(date(D::WeekdayLetter), Some(NumberFormat::Date(D::WeekdayLetter))),
        item(date(D::YearOnly), Some(NumberFormat::Date(D::YearOnly))),
        item(date(D::Year2), Some(NumberFormat::Date(D::Year2))),
        item(format!("{mdy} HH:mm"), dt(D::Mdy, T::Hm)),
        item(format!("{mdy} HH:mm:ss"), dt(D::Mdy, T::Hms)),
        item("yyMMdd".into(), Some(NumberFormat::Date(D::Yymmdd))),
        item("yyMMdd HH:mm".into(), dt(D::Yymmdd, T::Hm)),
        item("yyMMdd HH:mm:ss".into(), dt(D::Yymmdd, T::Hms)),
        item("yyMMdd HHmm".into(), dt(D::Yymmdd, T::Hhmm)),
        item("yyMMdd HHmmss".into(), dt(D::Yymmdd, T::Hhmmss)),
        item(date(D::MonthShort), Some(NumberFormat::Date(D::MonthShort))),
        item(date(D::MonthLetter), Some(NumberFormat::Date(D::MonthLetter))),
        item(date(D::Quarter), Some(NumberFormat::Date(D::Quarter))),
        // The user's custom formats of Origin's Options: Argos has none.
        item(format!("{} (Global Custom1)", date(D::DmyDash)), None),
        item("hh:mm:ss.#### (Global Custom2)".into(), None),
        item("Custom Display".into(), None),
    ]
}

/// The Display list of a time fill: Origin's 18 items.
fn time_displays() -> Vec<Display> {
    use TimePattern as T;
    let item = |label: &str, p: Option<T>| Display { label: label.into(), format: p.map(NumberFormat::Time) };
    vec![
        item("HH:mm", Some(T::Hm)),
        item("HH", Some(T::H)),
        item("HH:mm:ss", Some(T::Hms)),
        item("HH:mm:ss.##", Some(T::HmsCs)),
        item("hh pm", Some(T::H12)),
        item("hh:mm pm", Some(T::Hm12)),
        item("mm:ss", Some(T::Ms)),
        item("mm:ss.##", Some(T::MsCs)),
        item("HHmm", Some(T::Hhmm)),
        item("HHmmss", Some(T::Hhmmss)),
        item("HH:mm:ss.###", Some(T::HmsMs)),
        item("DDD", Some(T::ElapsedD)),
        item("DDD:HH", Some(T::ElapsedDh)),
        item("DDD:HH:mm", Some(T::ElapsedDhm)),
        item("DDD:HH:mm:ss", Some(T::ElapsedDhms)),
        item("DDD:HH:mm:ss.##", Some(T::ElapsedDhmsCs)),
        item("DDD:HH:mm:ss.######", Some(T::ElapsedDhmsMicro)),
        item("Custom Display", None),
    ]
}

/// A row of the window: the label in bold and an edit box, greyed with the label when `enabled` is off.
fn edit_row(ui: &mut egui::Ui, label: &str, value: &mut String, enabled: bool) {
    let label = ui.add_enabled(enabled, egui::Label::new(RichText::new(label).strong()));
    ui.add_enabled(enabled, egui::TextEdit::singleline(value).desired_width(120.0)).labelled_by(label.id);
    ui.end_row();
}

/// Reads a whole number of 1 or more.
fn count(text: &str) -> Option<usize> {
    text.trim().parse::<usize>().ok().filter(|n| *n >= 1)
}

pub struct FillPatternDialog {
    pub kind: FillKind,
    columns: Vec<ColumnId>,
    /// The row count of the first column's sheet: what Auto gives a random set.
    rows: usize,
    from: String,
    to: String,
    inc: String,
    random: bool,
    each: String,
    sequence: String,
    /// The Total Number of Whole Set typed when Auto is off (random mode).
    size: String,
    auto: bool,
    // Dates and times.
    time: bool,
    unit: DateUnit,
    /// The chosen Display item (an index into the date or time list).
    display: usize,
    // Text.
    text: String,
    problem: Option<String>,
}

impl FillPatternDialog {
    /// A window for `columns` (`rows` is the sheet's row count) with Origin's defaults: numbers 1 to
    /// 10 by 1; dates from today for ten days and times from 00:00 to now, both by 1 hour; each value
    /// and the run once, a random set the size of the sheet (Auto).
    pub fn new(kind: FillKind, columns: Vec<ColumnId>, rows: usize) -> Self {
        let mut d = FillPatternDialog {
            kind,
            columns,
            rows,
            from: "1".into(),
            to: "10".into(),
            inc: "1".into(),
            random: false,
            each: "1".into(),
            sequence: "1".into(),
            size: "10".into(),
            auto: true,
            time: false,
            unit: DateUnit::Hour,
            display: 0,
            text: String::new(),
            problem: None,
        };
        if kind == FillKind::Dates {
            d.reset_range();
        }
        d
    }

    fn displays(&self) -> Vec<Display> {
        if self.time { time_displays() } else { date_displays(now().floor()) }
    }

    /// The Display item's column format.
    fn format(&self) -> Option<NumberFormat> {
        self.displays().into_iter().nth(self.display).and_then(|d| d.format)
    }

    /// The From and To texts in the chosen Display: dates from today for ten days, times from 00:00 to now.
    fn reset_range(&mut self) {
        let today = now().floor();
        let (from, to) = if self.time { (0.0, now() - today) } else { (today, today + 10.0) };
        self.set_range(from, to);
    }

    fn set_range(&mut self, from: f64, to: f64) {
        let format = self.format().unwrap_or(if self.time {
            NumberFormat::Time(TimePattern::Hm)
        } else {
            NumberFormat::Date(DatePattern::Mdy)
        });
        self.from = format.format(from);
        self.to = format.format(to);
    }

    /// Re-shows From and To in a newly chosen Display.
    fn change_display(&mut self, display: usize) {
        let read = |t: &str, time: bool| {
            datetime::parse(t.trim(), Default::default()).map(|p| if time { p.value.fract() } else { p.value })
        };
        let (from, to) = (read(&self.from, self.time), read(&self.to, self.time));
        self.display = display;
        if let (Some(from), Some(to)) = (from, to) {
            self.set_range(from, to);
        }
    }

    fn read_date(&self, text: &str) -> Result<f64, String> {
        datetime::parse(text.trim(), Default::default())
            .map(|p| if self.time { p.value.fract() } else { p.value })
            .ok_or_else(|| format!("'{text}' is not a {}", if self.time { "time" } else { "date" }))
    }

    fn read_number(text: &str, what: &str) -> Result<f64, String> {
        text.trim().parse::<f64>().ok().filter(|v| v.is_finite()).ok_or_else(|| format!("{what} must be a number"))
    }

    /// The size of a random set: the sheet's row count under Auto, else what was typed.
    fn random_size(&self) -> Result<usize, String> {
        if self.auto {
            Ok(self.rows.max(1))
        } else {
            count(&self.size).ok_or_else(|| "Total Number of Whole Set must be a whole number of 1 or more".into())
        }
    }

    /// The fill the window asks for, or why it cannot be made.
    pub fn pattern(&self) -> Result<FillPattern, String> {
        let mode = if self.random { FillMode::Random } else { FillMode::Repeat };
        let each = count(&self.each).ok_or("Repeat Times for Each Value must be a whole number of 1 or more")?;
        let sequence =
            count(&self.sequence).ok_or("Repeat Times for The Sequence must be a whole number of 1 or more")?;
        let size = if self.random { self.random_size()? } else { self.size.trim().parse().unwrap_or(10) };
        Ok(match self.kind {
            FillKind::Numbers => FillPattern::Numbers {
                from: Self::read_number(&self.from, "From")?,
                to: Self::read_number(&self.to, "To")?,
                inc: Self::read_number(&self.inc, "Increment")?,
                mode,
                each,
                sequence,
                size,
            },
            FillKind::Dates => FillPattern::Dates {
                time: self.time,
                from: self.read_date(&self.from)?,
                to: self.read_date(&self.to)?,
                inc: Self::read_number(&self.inc, "Increment")?,
                unit: self.unit,
                mode,
                each,
                sequence,
                size,
                format: self.format(),
            },
            FillKind::Text => {
                if self.text.trim().is_empty() {
                    return Err("Text to Repeat can not be empty.".into());
                }
                FillPattern::Text { text: self.text.clone(), mode, each, sequence, size }
            }
        })
    }

    /// The Total Number of Whole Set in Repeat mode: the values of the run times both repeat counts.
    fn repeat_total(&self) -> usize {
        let run = match self.kind {
            FillKind::Numbers => {
                let (from, to, inc) = (self.from.trim().parse(), self.to.trim().parse(), self.inc.trim().parse());
                match (from, to, inc) {
                    (Ok(f), Ok(t), Ok(i)) => argos_core::fill_pattern::number_run(f, t, i).map_or(0, |r| r.len()),
                    _ => 0,
                }
            }
            FillKind::Dates => {
                match (self.read_date(&self.from), self.read_date(&self.to), self.inc.trim().parse::<f64>()) {
                    (Ok(f), Ok(t), Ok(i)) => {
                        argos_core::fill_pattern::number_run(f, t, i * self.unit.days()).map_or(0, |r| r.len())
                    }
                    _ => 0,
                }
            }
            FillKind::Text => {
                let items = argos_core::fill_pattern::text_items(&self.text).len();
                if items == 0 {
                    return EMPTY_TEXT_TOTAL;
                }
                items
            }
        };
        run * count(&self.each).unwrap_or(1) * count(&self.sequence).unwrap_or(1)
    }

    pub fn set_problem(&mut self, p: String) {
        self.problem = Some(p);
    }

    pub fn show(&mut self, ctx: &egui::Context) -> FillOutcome {
        let mut outcome = FillOutcome::Open;
        let mut open = true;
        egui::Window::new(self.kind.title())
            .id(egui::Id::new("fill_pattern"))
            .collapsible(false)
            .resizable(false)
            .open(&mut open)
            .show(ctx, |ui| {
                dialog_theme_row(ui);
                description_row(ui, self.kind.description());
                ui.separator();
                egui::Grid::new("fill_pattern_grid").num_columns(2).spacing([14.0, 6.0]).show(ui, |ui| {
                    match self.kind {
                        FillKind::Numbers => self.number_rows(ui),
                        FillKind::Dates => self.date_rows(ui),
                        FillKind::Text => self.text_rows(ui),
                    }
                    ui.strong("Mode");
                    ui.horizontal(|ui| {
                        ui.radio_value(&mut self.random, false, "Repeat");
                        ui.radio_value(&mut self.random, true, "Random");
                    });
                    ui.end_row();
                    // Random mode greys the two repeat counts and shows the set size, with Auto.
                    edit_row(ui, "Repeat Times for Each Value", &mut self.each, !self.random);
                    edit_row(ui, "Repeat Times for The Sequence", &mut self.sequence, !self.random);
                    let total_label = ui.strong("Total Number of Whole Set");
                    ui.horizontal(|ui| {
                        let blue = Color32::from_rgb(0, 0, 230);
                        if !self.random {
                            ui.label(RichText::new(self.repeat_total().to_string()).color(blue));
                        } else {
                            if self.auto {
                                ui.label(RichText::new(self.rows.to_string()).color(blue));
                            } else {
                                ui.add(egui::TextEdit::singleline(&mut self.size).desired_width(120.0))
                                    .labelled_by(total_label.id);
                            }
                            ui.checkbox(&mut self.auto, "Auto");
                        }
                    });
                    ui.end_row();
                });
                let empty_text = self.kind == FillKind::Text && self.text.trim().is_empty();
                ui.separator();
                if empty_text {
                    ui.label(RichText::new("Text to Repeat can not be empty.").strong().color(Color32::RED));
                } else if let Some(p) = &self.problem {
                    ui.label(RichText::new(p).color(Color32::from_rgb(190, 30, 30)));
                }
                ui.horizontal(|ui| {
                    if ui.add_enabled(!empty_text, push(egui::Button::new("OK"))).clicked() {
                        match self.pattern() {
                            Ok(p) => outcome = FillOutcome::Fill(self.columns.clone(), p),
                            Err(e) => self.problem = Some(e),
                        }
                    }
                    if ui.push_button("Cancel").clicked() {
                        outcome = FillOutcome::Closed;
                    }
                });
                if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    outcome = FillOutcome::Closed;
                }
            });
        if !open { FillOutcome::Closed } else { outcome }
    }

    /// From, To and Increment.
    fn number_rows(&mut self, ui: &mut egui::Ui) {
        edit_row(ui, "From", &mut self.from, true);
        edit_row(ui, "To", &mut self.to, true);
        edit_row(ui, "Increment", &mut self.inc, true);
    }

    /// Format, Display, From, To, Increment and Increment Unit.
    fn date_rows(&mut self, ui: &mut egui::Ui) {
        ui.strong("Format");
        ui.horizontal(|ui| {
            let was = self.time;
            ui.radio_value(&mut self.time, false, "Date");
            ui.radio_value(&mut self.time, true, "Time");
            if self.time != was {
                // Origin starts each format over: the first Display item, the default range.
                self.display = 0;
                self.reset_range();
            }
        });
        ui.end_row();
        ui.strong("Display");
        let displays = self.displays();
        let shown = displays.get(self.display).map_or(String::new(), |d| d.label.clone());
        let mut picked = None;
        egui::ComboBox::from_id_salt("fill_display").width(180.0).selected_text(shown).show_ui(ui, |ui| {
            for (i, d) in displays.iter().enumerate() {
                let item = egui::Button::selectable(self.display == i, &d.label);
                if ui.add_enabled(d.format.is_some(), item).clicked() {
                    picked = Some(i);
                }
            }
        });
        if let Some(i) = picked {
            self.change_display(i);
        }
        ui.end_row();
        edit_row(ui, "From", &mut self.from, true);
        edit_row(ui, "To", &mut self.to, true);
        edit_row(ui, "Increment", &mut self.inc, true);
        ui.strong("Increment Unit");
        egui::ComboBox::from_id_salt("fill_unit").selected_text(self.unit.name()).show_ui(ui, |ui| {
            for u in DateUnit::ALL {
                ui.selectable_value(&mut self.unit, u, u.name());
            }
        });
        ui.end_row();
    }

    /// The text box, as a labelled multi-line edit, with Origin's hint under it.
    fn text_rows(&mut self, ui: &mut egui::Ui) {
        let label = ui.strong("Text to Repeat");
        ui.add(egui::TextEdit::multiline(&mut self.text).desired_rows(5).desired_width(210.0)).labelled_by(label.id);
        ui.end_row();
        ui.label("");
        ui.label(RichText::new(TEXT_HINT).strong().color(Color32::from_rgb(0, 0, 230)));
        ui.end_row();
    }
}
