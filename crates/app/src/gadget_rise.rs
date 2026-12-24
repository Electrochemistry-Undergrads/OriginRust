//! The Rise Time gadget's settings, its Preferences window, what it draws and its output (T138, T788; graphing.md
//! "Rise Time gadget"). The names, the tabs, the defaults and the order of the quantities are those of OriginLab's
//! published pages of the gadget; the calculation is `argos_calc::risetime`.

use crate::dialogs::frame::{DialogButton, button_row};
use crate::gadget::sigmoid_number;
use argos_calc::risetime::{LevelMethod, LevelRule, RiseError, RiseOptions, RiseTime, StepDirection};
use argos_core::{Project, WindowId};
use eframe::egui::{self, Color32, Pos2, Rect, Stroke};

/// One quantity of the Quantities tab.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quantity {
    Name,
    Low,
    High,
    Height,
    RefLow,
    RefHigh,
    Range,
    T1,
    T2,
    Time,
    Velocity,
    MaxVelocity,
    NoiseLow,
    NoiseHigh,
}

/// The quantities in Origin's order, with whether they are written by default.
pub const QUANTITIES: [(Quantity, bool); 14] = [
    (Quantity::Name, true),
    (Quantity::Low, true),
    (Quantity::High, true),
    (Quantity::Height, false),
    (Quantity::RefLow, true),
    (Quantity::RefHigh, true),
    (Quantity::Range, false),
    (Quantity::T1, true),
    (Quantity::T2, true),
    (Quantity::Time, true),
    (Quantity::Velocity, false),
    (Quantity::MaxVelocity, false),
    (Quantity::NoiseLow, false),
    (Quantity::NoiseHigh, false),
];

impl Quantity {
    /// The label in the window, in the Results Log and over the column of the sheet.
    pub fn label(self, rising: bool, relative_noise: bool) -> String {
        let step = if rising { "Rise" } else { "Fall" };
        let unit = if relative_noise { ", % of step height" } else { "" };
        match self {
            Quantity::Name => "Dataset Identifier".to_string(),
            Quantity::Low => "Low State Level(VMin)".to_string(),
            Quantity::High => "High State Level(VMax)".to_string(),
            Quantity::Height => "Step Height(dV)".to_string(),
            Quantity::RefLow => "Low Reference Level(VrefMin)".to_string(),
            Quantity::RefHigh => "High Reference Level(VrefMax)".to_string(),
            Quantity::Range => format!("{step} Range(dVref)"),
            Quantity::T1 => "Time at Low Reference Level(T1)".to_string(),
            Quantity::T2 => "Time at High Reference Level(T2)".to_string(),
            Quantity::Time => format!("{step} Time(dT)"),
            Quantity::Velocity => format!("{step} Velocity(Velocity)"),
            Quantity::MaxVelocity => format!("Maximum {step} Velocity(MaxVelocity)"),
            Quantity::NoiseLow => format!("Noise Level Low(e1){unit}"),
            Quantity::NoiseHigh => format!("Noise Level High(e2){unit}"),
        }
    }

    /// The number; `None` for the name of the data.
    fn value(self, r: &RiseTime) -> Option<f64> {
        Some(match self {
            Quantity::Name => return None,
            Quantity::Low => r.low,
            Quantity::High => r.high,
            Quantity::Height => r.high - r.low,
            Quantity::RefLow => r.level_lo,
            Quantity::RefHigh => r.level_hi,
            Quantity::Range => r.level_hi - r.level_lo,
            Quantity::T1 => r.x_low,
            Quantity::T2 => r.x_high,
            Quantity::Time => r.time,
            Quantity::Velocity => r.velocity,
            Quantity::MaxVelocity => r.max_velocity,
            Quantity::NoiseLow => r.noise_low,
            Quantity::NoiseHigh => r.noise_high,
        })
    }
}

/// The settings of an open Rise Time gadget.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RiseSettings {
    pub options: RiseOptions,
    /// Fix ROI Position: the range cannot be dragged.
    pub fixed: bool,
    /// Which of [`QUANTITIES`] New Output writes.
    pub quantities: [bool; QUANTITIES.len()],
    /// Where New Output writes them.
    pub log: bool,
    pub sheet: bool,
    /// The lines drawn: the two state levels, the two reference levels (Rise Range), the two crossings (Rise Time).
    pub state_lines: bool,
    pub range_lines: bool,
    pub time_lines: bool,
}

impl Default for RiseSettings {
    fn default() -> Self {
        RiseSettings {
            options: RiseOptions::default(),
            fixed: false,
            quantities: QUANTITIES.map(|(_, on)| on),
            log: true,
            sheet: true,
            state_lines: true,
            range_lines: false,
            time_lines: false,
        }
    }
}

impl RiseSettings {
    /// The chosen quantities.
    fn chosen(&self) -> impl Iterator<Item = Quantity> + '_ {
        QUANTITIES.iter().zip(self.quantities).filter(|(_, on)| *on).map(|((q, _), _)| *q)
    }

    /// The lines of the Results Log, laid out as Origin prints them.
    pub fn log_lines(&self, name: &str, r: &RiseTime) -> Vec<String> {
        let labels: Vec<(String, String)> = self
            .chosen()
            .map(|q| {
                let text = q.value(r).map_or_else(|| name.to_string(), number);
                (q.label(r.rising, self.options.relative_noise), text)
            })
            .collect();
        let width = labels.iter().map(|(l, _)| l.chars().count()).max().unwrap_or(0) + 2;
        std::iter::once(format!("Results of {} Time", if r.rising { "Rise" } else { "Fall" }))
            .chain(labels.into_iter().map(|(l, v)| format!("  {l:<width$}{v}")))
            .collect()
    }
}

/// A number as Origin prints it here (up to five decimals), or with six significant digits when it is so small that this
/// would lose them.
pub fn number(v: f64) -> String {
    if v != 0.0 && v.abs() < 0.01 { argos_core::format::format_general(v, 6) } else { sigmoid_number(v) }
}

/// The label over the range.
pub fn label(found: &Result<RiseTime, RiseError>) -> String {
    match found {
        Ok(r) => {
            let step = if r.rising { "Rise" } else { "Fall" };
            format!("{step} Time={}\n{step} Range={}", number(r.time), number(r.level_hi - r.level_lo))
        }
        Err(e) => format!("Rise Time: {e}"),
    }
}

/// Draws the state levels (red, over the range), the reference levels and the two times (blue, over the whole frame)
/// and the two crossings. `at` maps a point of the plot to the screen.
pub fn draw(
    painter: &egui::Painter,
    range: Rect,
    frame: Rect,
    s: &RiseSettings,
    r: &RiseTime,
    at: &dyn Fn(f64, f64) -> Pos2,
) {
    let (low, high) = (at(r.x_low, r.level_lo), at(r.x_high, r.level_hi));
    let red = Stroke::new(1.0_f32, Color32::from_rgb(255, 0, 0));
    let blue = Stroke::new(1.0_f32, Color32::from_rgb(0, 0, 255));
    let painter = painter.with_clip_rect(painter.clip_rect().intersect(frame.expand(1.0)));
    if s.state_lines {
        for v in [r.low, r.high] {
            painter.hline(range.x_range(), at(r.x_low, v).y, red);
        }
    }
    for p in [low, high] {
        if s.range_lines {
            painter.hline(frame.x_range(), p.y, blue);
        }
        if s.time_lines {
            painter.vline(p.x, frame.y_range(), blue);
        }
    }
    for p in [low, high] {
        painter.rect(
            Rect::from_center_size(p, egui::vec2(8.0, 8.0)),
            0.0,
            Color32::from_rgb(255, 0, 0),
            Stroke::new(1.0_f32, Color32::BLACK),
            egui::StrokeKind::Inside,
        );
    }
}

/// The long name of the workbook that collects a graph's results, Origin's `[%H-QkRiseTime]`.
pub fn book_name(project: &Project, graph: WindowId) -> String {
    format!("{}-QkRiseTime", project.graph(graph).map(|g| g.name.as_str()).unwrap_or_default())
}

/// The workbook with that long name, if there is one.
pub fn report_book(project: &Project, graph: WindowId) -> Option<WindowId> {
    let name = book_name(project, graph);
    project.workbooks().find(|b| b.long_name == name).map(|b| b.id)
}

/// Appends a row for each result to the sheet Result of the graph's workbook, which is made the first time. A quantity
/// goes to the column with its name; a new one gets a column at the end, empty in the rows above.
pub fn write_results(p: &mut Project, graph: WindowId, s: &RiseSettings, results: &[(String, RiseTime)]) -> WindowId {
    use argos_core::{ColumnData, Designation};
    let book = report_book(p, graph).unwrap_or_else(|| {
        let name = book_name(p, graph);
        let book = p.add_workbook(&name);
        if let Some(sheet) = p.workbook_mut(book).and_then(|b| b.sheets.first_mut()) {
            sheet.name = "Result".to_string();
            sheet.columns.clear();
        }
        book
    });
    let columns = |p: &Project| -> Vec<(argos_core::ColumnId, String, usize)> {
        p.workbook(book)
            .and_then(|b| b.sheets.first())
            .map(|sheet| sheet.columns.iter().map(|c| (c.id, c.long_name.clone(), c.data.len())).collect())
            .unwrap_or_default()
    };
    for (name, r) in results {
        let row = columns(p).iter().map(|c| c.2).max().unwrap_or(0);
        let mut row_values: Vec<(argos_core::ColumnId, Option<f64>)> = Vec::new();
        for q in s.chosen() {
            let label = q.label(r.rising, s.options.relative_noise);
            let value = q.value(r);
            let known = columns(p).iter().find(|c| c.1 == label).map(|c| c.0);
            let id = known.or_else(|| {
                let designation = if value.is_none() { Designation::X } else { Designation::Y };
                let empty =
                    if value.is_none() { ColumnData::text(Vec::new()) } else { ColumnData::numeric(Vec::new()) };
                let id = p.add_column(book, 0, designation, empty).ok()?;
                p.column_mut(id)?.long_name = label;
                Some(id)
            });
            row_values.extend(id.map(|id| (id, value)));
        }
        for (id, _, _) in columns(p) {
            let value = row_values.iter().find(|v| v.0 == id);
            let Some(c) = p.column_mut(id) else { continue };
            if let Some(text) = c.text() {
                let mut v = text.to_vec();
                v.resize(row, String::new());
                v.push(if value.is_some_and(|v| v.1.is_none()) { name.clone() } else { String::new() });
                c.data = ColumnData::text(v);
            } else if let Some(numbers) = c.numeric() {
                let mut v = numbers.to_vec();
                v.resize(row, f64::NAN);
                v.push(value.and_then(|v| v.1).unwrap_or(f64::NAN));
                c.data = ColumnData::numeric(v);
            }
        }
    }
    book
}

/// The tabs of the Preferences window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RiseTab {
    #[default]
    RoiBox,
    Range,
    Quantities,
    Output,
    Display,
    Advanced,
}

impl RiseTab {
    pub const ALL: [RiseTab; 6] =
        [RiseTab::RoiBox, RiseTab::Range, RiseTab::Quantities, RiseTab::Output, RiseTab::Display, RiseTab::Advanced];
}

/// The Preferences window while it is open.
#[derive(Clone, Copy, Debug)]
pub struct RisePrefs {
    pub graph: WindowId,
    pub from: f64,
    pub to: f64,
    pub settings: RiseSettings,
    pub tab: RiseTab,
    /// The window came before the gadget: Cancel leaves no gadget.
    pub starting: bool,
}

impl RisePrefs {
    /// What stops OK.
    pub fn problem(&self) -> Option<&'static str> {
        let (s, o) = (&self.settings, &self.settings.options);
        if self.from == self.to || !self.from.is_finite() || !self.to.is_finite() {
            Some("X Scale: From and To must differ")
        } else if !(o.from > 0.0 && o.from < o.to && o.to < 100.0) {
            Some("From (%) must be above 0 and below To (%), and To (%) below 100")
        } else if o.method != LevelMethod::LargestTriangle
            && o.low.zip(o.high).is_some_and(|(low, high)| low.partial_cmp(&high) != Some(std::cmp::Ordering::Less))
        {
            Some("The High State Level must be above the Low State Level")
        } else if !s.log && !s.sheet {
            Some("Output To: choose Results Log, Append to Worksheet or both")
        } else if !s.quantities.contains(&true) {
            Some("Quantities: choose at least one")
        } else {
            None
        }
    }
}

fn rule_name(r: LevelRule) -> &'static str {
    match r {
        LevelRule::Average => "Average",
        LevelRule::MaximalMean => "Maximal Mean",
    }
}

fn method_name(m: LevelMethod) -> &'static str {
    match m {
        LevelMethod::LinearSearch => "Linear Search",
        LevelMethod::Histogram => "Histogram",
        LevelMethod::LargestTriangle => "Largest Triangle",
    }
}

fn direction_name(d: StepDirection) -> &'static str {
    match d {
        StepDirection::Auto => "Auto (Rise or Fall)",
        StepDirection::Rise => "Rise Time",
        StepDirection::Fall => "Fall Time",
    }
}

/// A row with a label and a drop-down list.
fn list<T: Copy + PartialEq>(
    ui: &mut egui::Ui,
    label: &str,
    enabled: bool,
    value: &mut T,
    all: &[T],
    name: fn(T) -> &'static str,
) {
    ui.add_enabled(enabled, egui::Label::new(label));
    ui.add_enabled_ui(enabled, |ui| {
        egui::ComboBox::from_id_salt(("rise", label)).selected_text(name(*value)).show_ui(ui, |ui| {
            for v in all {
                ui.selectable_value(value, *v, name(*v));
            }
        });
    });
    ui.end_row();
}

/// A row with a label and a number.
fn field(ui: &mut egui::Ui, label: &str, enabled: bool, value: egui::DragValue<'_>) {
    let l = ui.add_enabled(enabled, egui::Label::new(label));
    ui.add_enabled(enabled, value).labelled_by(l.id);
    ui.end_row();
}

/// A state level: what the method finds (blue) with Auto ticked, else a typed number.
fn level(ui: &mut egui::Ui, label: &str, enabled: bool, found: Option<f64>, value: &mut Option<f64>) {
    let l = ui.add_enabled(enabled, egui::Label::new(label));
    ui.horizontal(|ui| {
        match value.as_mut().filter(|_| enabled) {
            Some(v) => {
                let speed = if *v == 0.0 { 0.01 } else { v.abs() * 0.01 };
                ui.add(egui::DragValue::new(v).speed(speed)).labelled_by(l.id);
            }
            None => {
                ui.colored_label(Color32::from_rgb(0, 0, 200), found.map_or("--".to_string(), number));
            }
        }
        let mut auto = value.is_none() || !enabled;
        if ui.add_enabled(enabled, egui::Checkbox::new(&mut auto, "Auto")).changed() {
            *value = (!auto).then(|| found.unwrap_or(0.0));
        }
    });
    ui.end_row();
}

/// The Preferences window. `found` is the result with the settings as they stand. Returns the pressed button, Cancel
/// when the window is closed.
pub fn prefs_window(
    ctx: &egui::Context,
    p: &mut RisePrefs,
    found: &Result<RiseTime, RiseError>,
) -> Option<DialogButton> {
    let mut open = true;
    let mut done = None;
    // Origin's titles: the settings window that comes before the gadget, and the one from its menu.
    let title = if p.starting { "Rise Time: addtool_rise_time" } else { "Rise Time Preferences" };
    let rising = match p.settings.options.direction {
        StepDirection::Auto => found.as_ref().map_or(true, |r| r.rising),
        d => d == StepDirection::Rise,
    };
    let step = if rising { "Rise" } else { "Fall" };
    egui::Window::new(title)
        .id(egui::Id::new("rise_time_prefs"))
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .default_width(470.0)
        .default_pos([640.0, 90.0])
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                for (tab, name) in [
                    (RiseTab::RoiBox, "ROI Box"),
                    (RiseTab::Range, if rising { "Rise Range" } else { "Fall Range" }),
                    (RiseTab::Quantities, "Quantities"),
                    (RiseTab::Output, "Output To"),
                    (RiseTab::Display, "Display on Graph"),
                    (RiseTab::Advanced, "Advanced"),
                ] {
                    ui.selectable_value(&mut p.tab, tab, name);
                }
            });
            ui.separator();
            let s = &mut p.settings;
            let o = &mut s.options;
            let triangle = o.method == LevelMethod::LargestTriangle;
            let linear = o.method == LevelMethod::LinearSearch;
            let typed = !triangle && o.low.is_some() && o.high.is_some();
            egui::Grid::new(("rise_time_prefs_grid", p.tab as u8)).num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
                match p.tab {
                    RiseTab::RoiBox => {
                        let speed = ((p.to - p.from).abs() * 0.005).max(1e-9);
                        field(ui, "X Scale From", true, egui::DragValue::new(&mut p.from).speed(speed));
                        field(ui, "X Scale To", true, egui::DragValue::new(&mut p.to).speed(speed));
                        ui.label("");
                        ui.checkbox(&mut s.fixed, "Fixed (Prevent moving by ROI)");
                        ui.end_row();
                        let all = [StepDirection::Auto, StepDirection::Rise, StepDirection::Fall];
                        list(ui, "Tool", true, &mut o.direction, &all, direction_name);
                        let all = [LevelMethod::LinearSearch, LevelMethod::Histogram, LevelMethod::LargestTriangle];
                        list(ui, "Method", !typed, &mut o.method, &all, method_name);
                    }
                    RiseTab::Range => {
                        let got = found.as_ref().ok();
                        level(ui, "High State Level", !triangle, got.map(|r| r.high), &mut o.high);
                        level(ui, "Low State Level", !triangle, got.map(|r| r.low), &mut o.low);
                        let percent = |v| egui::DragValue::new(v).speed(0.5).range(0.1..=99.9);
                        field(ui, "From (%) of Step Height", true, percent(&mut o.from));
                        field(ui, "To (%) of Step Height", true, percent(&mut o.to));
                    }
                    RiseTab::Quantities => {
                        for ((q, _), on) in QUANTITIES.iter().zip(&mut s.quantities) {
                            ui.checkbox(on, q.label(rising, false));
                            ui.end_row();
                        }
                    }
                    RiseTab::Output => {
                        ui.checkbox(&mut s.log, "Results Log");
                        ui.end_row();
                        ui.checkbox(&mut s.sheet, "Append to Worksheet");
                        ui.label("[<graph>-QkRiseTime]Result");
                        ui.end_row();
                    }
                    RiseTab::Display => {
                        ui.checkbox(&mut s.state_lines, "State Level");
                        ui.end_row();
                        ui.checkbox(&mut s.time_lines, format!("{step} Time"));
                        ui.end_row();
                        // The tab above has the same words.
                        ui.checkbox(&mut s.range_lines, format!("{step} Range (reference levels)"));
                        ui.end_row();
                    }
                    RiseTab::Advanced => {
                        let rules = [LevelRule::Average, LevelRule::MaximalMean];
                        list(ui, "Low Level Determine", linear, &mut o.low_rule, &rules, rule_name);
                        list(ui, "High Level Determine", linear, &mut o.high_rule, &rules, rule_name);
                        let points = egui::DragValue::new(&mut o.smooth).range(1..=200);
                        field(ui, "Smooth Points", linear, points);
                        let points = egui::DragValue::new(&mut o.smooth_area).range(1..=50);
                        let area = if rising { "Rising" } else { "Falling" };
                        field(ui, &format!("Smooth Points on {area} Area"), true, points);
                        let percent = egui::DragValue::new(&mut o.tolerance).speed(0.01).range(0.0..=100.0);
                        field(ui, "Tolerance (Percentage)", !triangle && !typed, percent);
                        let bins = egui::DragValue::new(&mut o.bins).range(3..=100_000);
                        field(ui, "Number of Bins", o.method == LevelMethod::Histogram, bins);
                        ui.label("Noise Level Unit");
                        ui.vertical(|ui| {
                            ui.radio_value(&mut o.relative_noise, false, "Absolute Value");
                            ui.radio_value(&mut o.relative_noise, true, "Relative to Step Size (%)");
                        });
                        ui.end_row();
                    }
                }
            });
            ui.add_space(4.0);
            // What the settings give, so that a method can be judged before OK.
            ui.colored_label(Color32::from_rgb(0, 0, 200), label(found).replace('\n', ", "));
            ui.add_space(4.0);
            // In a row of its own: the button row alone would take the rest of the window's height.
            done = ui.horizontal(|ui| button_row(ui, false)).inner;
        });
    if open { done } else { Some(DialogButton::Cancel) }
}
