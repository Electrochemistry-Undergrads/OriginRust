//! The Rise Time gadget's settings, its Preferences window, what it draws and its output (T138, T788; graphing.md
//! "Rise Time gadget"). The names, the tabs, the defaults and the order of the quantities are those of OriginLab's
//! published pages of the gadget; the calculation is `argos_calc::risetime`.

use crate::dialogs::frame::{DialogButton, button_row};
use crate::gadget::sigmoid_number;
use argos_calc::risetime::{LevelMethod, LevelRule, RiseError, RiseOptions, RiseTime, StepDirection};
use argos_core::datetime::{DatePattern, TimePattern};
use argos_core::format::{Meaning, NumberFormat};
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

    /// Whether the quantity is a place on the X axis.
    fn is_place(self) -> bool {
        matches!(self, Quantity::T1 | Quantity::T2)
    }

    /// The text in the Results Log. The two levels of a pair and the two times get enough digits to tell them apart.
    fn text(self, m: &Measured) -> String {
        let r = &m.result;
        match self {
            Quantity::Name => m.name.clone(),
            Quantity::Low => apart(r.low, r.high),
            Quantity::High => apart(r.high, r.low),
            Quantity::RefLow => apart(r.level_lo, r.level_hi),
            Quantity::RefHigh => apart(r.level_hi, r.level_lo),
            // The dates and times below show thousandths of a second.
            Quantity::T1 | Quantity::T2 if m.dates.is_some() && (r.time == 0.0 || r.time >= 0.1 / 86_400.0) => {
                let v = if self == Quantity::T1 { r.x_low } else { r.x_high };
                m.dates.unwrap_or_default().format(v)
            }
            Quantity::T1 => apart(r.x_low, r.x_high),
            Quantity::T2 => apart(r.x_high, r.x_low),
            _ => self.value(r).map(number).unwrap_or_default(),
        }
    }
}

/// The result for one curve, as New Output writes it.
#[derive(Clone, Debug)]
pub struct Measured {
    pub name: String,
    /// The format of T1 and T2 when X holds dates or times.
    pub dates: Option<NumberFormat>,
    pub result: RiseTime,
}

/// The format in which the places on the X axis of a plot are written when its X column holds dates or times. A crossing
/// lies between the points, so it is written to the thousandth of a second even when the column shows days only.
pub fn date_format(project: &Project, graph: WindowId, layer: usize, plot: usize) -> Option<NumberFormat> {
    let x = project.graph(graph)?.layers.get(layer)?.plots.get(plot)?.x?;
    let format = project.column(x)?.format;
    match format.meaning() {
        Meaning::Date | Meaning::DateTime => {
            // A pattern without the day, the month or the year does not tell the date.
            let date = match format {
                NumberFormat::Date(d) | NumberFormat::DateTime(d, _) if d.is_whole() => d,
                _ => DatePattern::Iso,
            };
            Some(NumberFormat::DateTime(date, TimePattern::HmsMs))
        }
        Meaning::Time { elapsed: true } => Some(NumberFormat::Time(TimePattern::ElapsedDhmsMicro)),
        Meaning::Time { elapsed: false } => Some(NumberFormat::Time(TimePattern::HmsMs)),
        _ => None,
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
    pub fn log_lines(&self, m: &Measured) -> Vec<String> {
        let r = &m.result;
        let labels: Vec<(String, String)> =
            self.chosen().map(|q| (q.label(r.rising, self.options.relative_noise), q.text(m))).collect();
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

/// [`number`] for `v`, one of a pair with `other`: with more digits (up to 15) when those would not show the distance
/// between the two to a thousandth, as for levels on a large offset or times in seconds since 1970.
fn apart(v: f64, other: f64) -> String {
    let step = (v - other).abs();
    let shown = |v: f64| number(v).parse::<f64>().is_ok_and(|t| (t - v).abs() <= step / 1000.0);
    if v == 0.0 || step == 0.0 || !step.is_finite() || (shown(v) && shown(other)) {
        return number(v);
    }
    let digits = v.abs().log10().floor() - step.log10().floor() + 5.0;
    argos_core::format::format_general(v, digits.clamp(6.0, 15.0) as usize)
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

/// The name of the sheet with the results.
const RESULT_SHEET: &str = "Result";

/// The place of the sheet Result in the workbook. Other sheets, before it too, are the user's.
pub fn report_sheet(project: &Project, book: WindowId) -> Option<usize> {
    let plain = |s: &argos_core::Worksheet| s.graph_sheet.is_none() && s.notes_text.is_none();
    project.workbook(book)?.sheets.iter().position(|s| s.name.eq_ignore_ascii_case(RESULT_SHEET) && plain(s))
}

/// Appends a row for each result to the sheet Result of the graph's workbook, which is made the first time. A quantity
/// goes to the column with its name; a new one gets a column at the end, empty in the rows above. T1 and T2 of dates do
/// not share a column with plain numbers.
pub fn write_results(p: &mut Project, graph: WindowId, s: &RiseSettings, results: &[Measured]) -> WindowId {
    use argos_core::{ColumnData, Designation};
    let book = report_book(p, graph).unwrap_or_else(|| {
        let name = book_name(p, graph);
        let book = p.add_workbook(&name);
        if let Some(b) = p.workbook_mut(book) {
            b.sheets.clear();
        }
        book
    });
    let index = report_sheet(p, book).unwrap_or_else(|| {
        p.workbook_mut(book).map_or(0, |b| {
            b.sheets.push(argos_core::Worksheet::new(RESULT_SHEET));
            b.sheets.len() - 1
        })
    });
    // Each column with its long name, its length and whether it shows dates.
    let columns = |p: &Project| -> Vec<(argos_core::ColumnId, String, usize, bool)> {
        p.workbook(book)
            .and_then(|b| b.sheets.get(index))
            .map(|sheet| {
                let column =
                    |c: &argos_core::Column| (c.id, c.long_name.clone(), c.data.len(), c.format.is_date_time());
                sheet.columns.iter().map(column).collect()
            })
            .unwrap_or_default()
    };
    for Measured { name, dates, result: r } in results {
        let row = columns(p).iter().map(|c| c.2).max().unwrap_or(0);
        let mut row_values: Vec<(argos_core::ColumnId, Option<f64>)> = Vec::new();
        for q in s.chosen() {
            let label = q.label(r.rising, s.options.relative_noise);
            let value = q.value(r);
            let format = dates.filter(|_| q.is_place());
            let fits = |c: &(_, String, _, bool)| c.1 == label && (!q.is_place() || c.3 == format.is_some());
            let known = columns(p).iter().find(|c| fits(c)).map(|c| c.0);
            let id = known.or_else(|| {
                let designation = if value.is_none() { Designation::X } else { Designation::Y };
                let empty =
                    if value.is_none() { ColumnData::text(Vec::new()) } else { ColumnData::numeric(Vec::new()) };
                let id = p.add_column(book, index, designation, empty).ok()?;
                let c = p.column_mut(id)?;
                c.long_name = label;
                if let Some(format) = format {
                    // Wide enough for a date with a time to the thousandth of a second.
                    (c.format, c.width) = (format, Some(24));
                }
                Some(id)
            });
            row_values.extend(id.map(|id| (id, value)));
        }
        for (id, ..) in columns(p) {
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
    /// The range and Fix ROI Position of the gadget as last read: a change on the graph goes into the window.
    pub seen: (f64, f64, bool),
    pub settings: RiseSettings,
    pub tab: RiseTab,
    /// The window came before the gadget: Cancel leaves no gadget.
    pub starting: bool,
}

impl RisePrefs {
    /// Takes over the range and Fix ROI Position when they changed on the graph while the window is open.
    pub fn follow(&mut self, x0: f64, x1: f64, fixed: bool) {
        if (x0, x1) != (self.seen.0, self.seen.1) {
            (self.from, self.to) = (x0.min(x1), x0.max(x1));
        }
        if fixed != self.seen.2 {
            self.settings.fixed = fixed;
        }
        self.seen = (x0, x1, fixed);
    }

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

/// A state level: what the method finds (blue) with Auto ticked, else a typed number. `found` holds this level and the
/// other one.
fn level(ui: &mut egui::Ui, label: &str, enabled: bool, found: Option<(f64, f64)>, value: &mut Option<f64>) {
    let l = ui.add_enabled(enabled, egui::Label::new(label));
    ui.horizontal(|ui| {
        match value.as_mut().filter(|_| enabled) {
            Some(v) => {
                let speed = if *v == 0.0 { 0.01 } else { v.abs() * 0.01 };
                ui.add(egui::DragValue::new(v).speed(speed)).labelled_by(l.id);
            }
            None => {
                ui.colored_label(
                    Color32::from_rgb(0, 0, 200),
                    found.map_or("--".to_string(), |(v, other)| apart(v, other)),
                );
            }
        }
        let mut auto = value.is_none() || !enabled;
        if ui.add_enabled(enabled, egui::Checkbox::new(&mut auto, "Auto")).changed() {
            *value = (!auto).then(|| found.map_or(0.0, |f| f.0));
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
                        level(ui, "High State Level", !triangle, got.map(|r| (r.high, r.low)), &mut o.high);
                        level(ui, "Low State Level", !triangle, got.map(|r| (r.low, r.high)), &mut o.low);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pair_of_numbers_can_be_told_apart() {
        for (a, b, want) in [
            // As Origin prints them.
            (759.13545, 759.84248, ["759.13545", "759.84248"]),
            (-0.22525, 3.9647, ["-0.22525", "3.9647"]),
            (0.0, 10.0, ["0", "10"]),
            // Seconds since 1970, an hour apart; a day number, eight hours apart; a small step on an offset.
            (1.7e9, 1.7e9 + 3600.0, ["1700000000", "1700003600"]),
            (2_460_310.75, 2_460_311.083_333_333, ["2460310.75", "2460311.08333"]),
            (5.0, 5.000_001_25, ["5", "5.00000125"]),
            (1e6, 3e6, ["1E6", "3E6"]),
            (1e12, 1e12, ["1E12", "1E12"]),
        ] {
            assert_eq!([apart(a, b), apart(b, a)], want);
        }
        // No more digits than the numbers have.
        assert_eq!(apart(1e9 + 0.1, 1e9 + 0.100_001), "1000000000.1");
    }

    #[test]
    fn a_custom_date_or_time_column_gives_the_format_of_the_built_in_one() {
        let mut p = Project::new();
        let book = p.add_workbook("data");
        let x = p.add_column(book, 0, argos_core::Designation::X, argos_core::ColumnData::numeric(vec![0.1])).unwrap();
        let y = p.add_column(book, 0, argos_core::Designation::Y, argos_core::ColumnData::numeric(vec![1.0])).unwrap();
        let graph = p.add_graph(argos_core::template::Template::Line);
        p.add_plot_xy(graph, 0, Some(x), y, None).unwrap();
        let mut format = |f: NumberFormat| {
            p.column_mut(x).unwrap().format = f;
            date_format(&p, graph, 0, 0)
        };
        let iso = NumberFormat::DateTime(DatePattern::Iso, TimePattern::HmsMs);
        for (code, built_in, want) in [
            ("THH:mm", Some(TimePattern::Hm), Some(NumberFormat::Time(TimePattern::HmsMs))),
            ("T12", Some(TimePattern::ElapsedDh), Some(NumberFormat::Time(TimePattern::ElapsedDhmsMicro))),
            ("TDDD:HH", Some(TimePattern::ElapsedDh), Some(NumberFormat::Time(TimePattern::ElapsedDhmsMicro))),
            ("DMMM d", None, Some(iso)),
            ("CM0", None, None),
            (".2", None, None),
        ] {
            let custom = argos_core::format::FormatCode::new(code).unwrap();
            assert_eq!(format(NumberFormat::Custom(custom)), want, "{code}");
            if let Some(t) = built_in {
                assert_eq!(format(NumberFormat::Time(t)), want, "{t:?}");
            }
        }
    }

    #[test]
    fn times_of_dates_and_plain_numbers_have_columns_of_their_own() {
        let mut p = Project::new();
        let book = p.add_workbook("data");
        let column = |p: &mut Project, v: Vec<f64>, format| {
            let id = p.add_column(book, 0, argos_core::Designation::X, argos_core::ColumnData::numeric(v)).unwrap();
            p.column_mut(id).unwrap().format = format;
            id
        };
        let y = [0.0, 0.0, 5.0, 10.0, 10.0];
        let days = [2_460_310.0, 2_460_311.0, 2_460_312.0, 2_460_313.0, 2_460_314.0];
        let ids = [
            column(&mut p, days.to_vec(), NumberFormat::Date(DatePattern::MonthDay)),
            column(&mut p, vec![0.0, 1.0, 2.0, 3.0, 4.0], NumberFormat::General),
        ];
        let v = column(&mut p, y.to_vec(), NumberFormat::General);
        let graph = p.add_graph(argos_core::template::Template::Line);
        for x in ids {
            p.add_plot_xy(graph, 0, Some(x), v, None).unwrap();
        }
        let found = |p: &Project, plot: usize, x: &[f64]| Measured {
            name: "v".to_string(),
            dates: date_format(p, graph, 0, plot),
            result: argos_calc::risetime::rise_time(x, &y, (0, 4), &RiseOptions::default()).unwrap(),
        };
        let results = [found(&p, 0, &days), found(&p, 1, &[0.0, 1.0, 2.0, 3.0, 4.0])];
        // A pattern without the year gives way to the whole date.
        assert_eq!(results[0].dates, Some(NumberFormat::DateTime(DatePattern::Iso, TimePattern::HmsMs)));
        assert_eq!(results[1].dates, None);
        let s = RiseSettings::default();
        let report = write_results(&mut p, graph, &s, &results);
        assert_eq!(write_results(&mut p, graph, &s, &results), report);
        let sheet = &p.workbook(report).unwrap().sheets[0];
        let t1: Vec<_> = sheet.columns.iter().filter(|c| c.long_name.contains("(T1)")).collect();
        assert_eq!(t1.len(), 2);
        assert!(t1[0].format.is_date_time() && !t1[1].format.is_date_time());
        assert_eq!((t1[0].numeric().unwrap()[2], t1[1].numeric().unwrap()[3]), (2_460_311.2, 1.2));
        assert!(t1[0].numeric().unwrap()[3].is_nan() && t1[1].numeric().unwrap()[2].is_nan());
        assert_eq!(sheet.columns.iter().filter(|c| c.long_name.contains("(dT)")).count(), 1);
    }
}
