//! Options of Data Manipulation > Reduce by Group (T801) for the shared analysis window in `analysis.rs`. The tool is
//! `Tool::ReduceByGroup` of `argos_core::analysis` (spec: `docs/spec/analysis-tools.md` section 12.4).

use argos_core::analysis::{
    GroupDivide, GroupMethod, GroupReduceOptions, MergedX, MergedY, ReduceByGroupSpec, RowRange, Tool, parse_x_length,
    parse_x_value,
};
use argos_core::datetime::{self, DatePattern, TimePattern};
use argos_core::format::Meaning;
use argos_core::{ColumnId, Project};
use eframe::egui::{self, DragValue, Ui};

const METHODS: [(GroupMethod, &str); 4] = [
    (GroupMethod::EveryN, "Every N Points"),
    (GroupMethod::Groups, "By Number of Groups"),
    (GroupMethod::Increment, "By X Increment"),
    (GroupMethod::Reference, "By Reference Column(s)"),
];

/// How the X values of the input are written in the window.
#[derive(Clone, Copy, PartialEq)]
enum XKind {
    Number,
    /// Times of day without a date.
    Time,
    DateTime,
}

pub struct GroupOptions {
    spec: ReduceByGroupSpec,
    /// X and Y of the first input column.
    data: (Vec<f64>, Vec<f64>),
    /// The rows the window is set to use.
    rows: RowRange,
    /// Of these rows: the points with X and Y (0 when there is no such row), and their X range.
    points: usize,
    x_range: (f64, f64),
    x_kind: XKind,
    /// The columns of the sheet that can be a reference: all but the input columns.
    choices: Vec<(ColumnId, String)>,
}

impl Default for GroupOptions {
    fn default() -> Self {
        GroupOptions {
            spec: ReduceByGroupSpec::default(),
            data: (Vec::new(), Vec::new()),
            rows: RowRange::All,
            points: 0,
            x_range: (0.0, 1.0),
            x_kind: XKind::Number,
            choices: Vec::new(),
        }
    }
}

impl GroupOptions {
    /// Reads the points of the input columns. A chosen reference column that becomes an input is dropped.
    pub fn set_input(&mut self, project: &Project, columns: &[ColumnId], sheet_columns: &[(ColumnId, String)]) {
        self.choices = sheet_columns.iter().filter(|(id, _)| !columns.contains(id)).cloned().collect();
        self.spec.reference.retain(|r| self.choices.iter().any(|(id, _)| id == r));
        self.data = (Vec::new(), Vec::new());
        self.count_points();
        let Some((_, sheet, column)) = columns.first().and_then(|c| project.locate(*c)) else { return };
        let Some(y) = sheet.values_of(column) else { return };
        let x = sheet.column_index(column.id).and_then(|i| sheet.x_for(i)).filter(|x| x.id != column.id);
        let x = if column.sampling.is_some() { None } else { x };
        let numbers = x.and_then(|c| c.numeric());
        let at = |i: usize| match (&column.sampling, numbers) {
            (Some(_), _) | (None, None) => (i + 1) as f64,
            (None, Some(v)) => v.get(i).copied().unwrap_or(f64::NAN),
        };
        let sampled = column.sampling.as_ref().map(|s| s.values(y.len()));
        let xs: Vec<f64> = (0..y.len()).map(|i| sampled.as_ref().map_or_else(|| at(i), |s| s[i])).collect();
        self.data = (xs, y.to_vec());
        self.count_points();
        let (lo, hi) = self.points_in(RowRange::All).map_or((0.0, 1.0), |(_, range)| range);
        self.x_kind = match x.map(|c| c.format.meaning()) {
            Some(Meaning::Time { elapsed: false }) if lo >= 0.0 && hi < 1.0 => XKind::Time,
            Some(Meaning::Date | Meaning::DateTime) => XKind::DateTime,
            _ => XKind::Number,
        };
    }

    /// Says which rows the window is set to use; the Auto values and the numbers of points are those of these rows.
    pub fn use_rows(&mut self, rows: RowRange) {
        if self.rows != rows {
            self.rows = rows;
            self.count_points();
        }
    }

    /// How many points the rows hold and their X range; `None` without a point.
    fn points_in(&self, rows: RowRange) -> Option<(usize, (f64, f64))> {
        let (x, y) = &self.data;
        let (first, last) = rows.resolve(x, y.len())?;
        let used = || (first..=last).filter(|&i| x[i].is_finite() && y[i].is_finite()).map(|i| x[i]);
        let range = used().fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), x| (lo.min(x), hi.max(x)));
        (range.0 <= range.1).then(|| (used().count(), range))
    }

    fn count_points(&mut self) {
        // Rows without a point make no result; the fields then show the range of the whole column.
        (self.points, self.x_range) = self
            .points_in(self.rows)
            .unwrap_or_else(|| (0, self.points_in(RowRange::All).map_or((0.0, 1.0), |(_, range)| range)));
    }

    pub fn tool(&self) -> Tool {
        let o = self.spec.options;
        // Only what the window shows as usable counts.
        let options = GroupReduceOptions {
            points: o.points.filter(|_| o.method == GroupMethod::EveryN),
            groups: o.groups.filter(|_| o.method == GroupMethod::Groups),
            increment: o.increment.filter(|_| o.method == GroupMethod::Increment),
            start: o.start.filter(|_| o.uses_span()),
            end: o.end.filter(|_| o.uses_span()),
            ..o
        };
        Tool::ReduceByGroup(ReduceByGroupSpec {
            options,
            reference: self.spec.used_reference().to_vec(),
            group_info: self.spec.group_info,
        })
    }

    /// "Input Number of Points: 239, Output Number of Points: 50" of Origin's window, or what is wrong.
    fn summary(&self) -> Option<Result<String, String>> {
        if self.points == 0 {
            return None;
        }
        match self.spec.options.group_count(self.points, self.x_range.0, self.x_range.1) {
            Ok(Some(n)) => Some(Ok(format!("Input Number of Points: {}, Output Number of Points: {n}", self.points))),
            Ok(None) => None,
            Err(e) => Some(Err(e)),
        }
    }

    pub fn show(&mut self, ui: &mut Ui) {
        let (n, (lo, hi)) = (self.points, self.x_range);
        let kind = self.x_kind;
        let o = &mut self.spec.options;
        egui::Grid::new("reducexy").num_columns(2).spacing([14.0, 6.0]).show(ui, |ui| {
            let label = ui.label("SubGroup Method").id;
            combo(ui, "reducexy_method", &mut o.method, &METHODS).labelled_by(label);
            ui.end_row();
            if o.by_range() {
                let label = ui.label("Divide XY by").id;
                combo(
                    ui,
                    "reducexy_divide",
                    &mut o.divide,
                    &[(GroupDivide::SourceX, "Source X"), (GroupDivide::BinningX, "Binning X")],
                )
                .labelled_by(label)
                .on_hover_text(
                    "Source X counts the X ranges from the smallest X of the data; X Start and X End only place the X of \
                     the result.\nBinning X counts them from X Start and leaves out the points outside X Start to X End.",
                );
                ui.end_row();
            }
            let step = ((hi - lo) / 500.0).abs().max(1e-12);
            match o.method {
                GroupMethod::EveryN => {
                    let auto = o.points_used();
                    auto_row(ui, "N", &mut o.points, auto, |v| DragValue::new(v).range(1..=100_000_000));
                }
                GroupMethod::Groups => {
                    let auto = o.groups_used(n);
                    auto_row(ui, "Groups", &mut o.groups, auto, |v| DragValue::new(v).range(1..=10_000_000));
                }
                GroupMethod::Increment => {
                    let auto = o.increment_used(n, lo, hi);
                    auto_row(ui, "X Increment", &mut o.increment, auto, |v| {
                        length_field(DragValue::new(v).speed(step / 10.0).range(0.0..=f64::MAX), kind)
                    });
                }
                GroupMethod::Reference => {
                    ui.label("Reference Column(s)");
                    ui.vertical(|ui| {
                        if self.choices.is_empty() {
                            ui.weak("The sheet has no other column.");
                        }
                        egui::ScrollArea::vertical().id_salt("reducexy_reference").max_height(110.0).show(ui, |ui| {
                            for (id, label) in &self.choices {
                                let mut on = self.spec.reference.contains(id);
                                if ui.checkbox(&mut on, label).changed() {
                                    self.spec.reference.retain(|r| r != id);
                                    if on {
                                        self.spec.reference.push(*id);
                                    }
                                }
                            }
                        });
                    });
                    ui.end_row();
                    ui.label("");
                    ui.checkbox(&mut self.spec.group_info, "Output Group Info")
                        .on_hover_text("Also write the values of the reference columns, one row per group.");
                    ui.end_row();
                }
            }
            if o.by_range() {
                let used = o.uses_span();
                for (label, value, automatic) in [("X Start", &mut o.start, lo), ("X End", &mut o.end, hi)] {
                    let name = ui.add_enabled_ui(used, |ui| ui.label(label).id).inner;
                    span_field(ui, value, automatic, step, kind, used, name);
                    ui.end_row();
                }
            }
            if o.merged_x.of_range() && !o.by_range() {
                o.merged_x = MergedX::Average;
            }
            let ranges = o.by_range();
            let xs: Vec<(MergedX, &str)> =
                MergedX::ALL.iter().filter(|m| ranges || !m.of_range()).map(|m| (*m, m.label())).collect();
            let label = ui.label("Merged X by").id;
            combo(ui, "reducexy_x", &mut o.merged_x, &xs).labelled_by(label);
            ui.end_row();
            let label = ui.label("Merged Y by").id;
            let ys: Vec<(MergedY, &str)> = MergedY::ALL.iter().map(|m| (*m, m.label())).collect();
            combo(ui, "reducexy_y", &mut o.merged_y, &ys).labelled_by(label);
            ui.end_row();
        });
        match self.summary() {
            Some(Ok(text)) => {
                ui.colored_label(ui.visuals().hyperlink_color, text);
            }
            Some(Err(text)) => {
                ui.colored_label(ui.visuals().warn_fg_color, text);
            }
            None => {}
        }
        let o = &self.spec.options;
        if o.by_range() {
            ui.weak(match (o.merged_x.of_range(), o.divide) {
                (false, _) => "An X range without a point gives no row.",
                (true, GroupDivide::SourceX) => "An X range without a point gives Y = 0, as Origin's help shows it.",
                (true, GroupDivide::BinningX) => "An X range without a point gives a missing Y.",
            });
        }
        if kind != XKind::Number && o.method == GroupMethod::Increment && o.increment.is_some() {
            ui.weak("Type the increment as a time, such as 30 min, 1 hour or 2 days.");
        }
    }
}

fn combo<T: Copy + PartialEq>(ui: &mut Ui, id: &str, value: &mut T, choices: &[(T, &str)]) -> egui::Response {
    let shown = choices.iter().find(|(v, _)| v == value).map_or("", |(_, s)| *s);
    egui::ComboBox::from_id_salt(id)
        .selected_text(shown)
        .show_ui(ui, |ui| {
            for (v, label) in choices {
                ui.selectable_value(value, *v, *label);
            }
        })
        .response
}

/// A row with a value and its Auto box; unticking Auto starts from the automatic value.
fn auto_row<T: Copy + egui::emath::Numeric>(
    ui: &mut Ui,
    label: &str,
    value: &mut Option<T>,
    automatic: T,
    field: impl for<'a> Fn(&'a mut T) -> DragValue<'a>,
) {
    let name = ui.label(label).id;
    ui.horizontal(|ui| {
        let mut shown = value.unwrap_or(automatic);
        if ui.add_enabled(value.is_some(), field(&mut shown)).labelled_by(name).changed() {
            *value = Some(shown);
        }
        let mut auto = value.is_none();
        if ui.checkbox(&mut auto, "Auto").changed() {
            *value = (!auto).then_some(automatic);
        }
    });
    ui.end_row();
}

/// X Start or X End with its Auto box.
fn span_field(
    ui: &mut Ui,
    value: &mut Option<f64>,
    automatic: f64,
    speed: f64,
    kind: XKind,
    used: bool,
    name: egui::Id,
) {
    ui.push_id(name, |ui| {
        ui.add_enabled_ui(used, |ui| {
            ui.horizontal(|ui| {
                let mut shown = value.filter(|_| used).unwrap_or(automatic);
                let drag = DragValue::new(&mut shown).speed(speed);
                let drag = if kind == XKind::Number {
                    drag
                } else {
                    drag.custom_formatter(move |v, _| x_text(v, kind)).custom_parser(parse_x_value)
                };
                if ui.add_enabled(value.is_some(), drag).labelled_by(name).changed() {
                    *value = Some(shown);
                }
                let mut auto = value.is_none();
                if ui.checkbox(&mut auto, "Auto").changed() {
                    *value = (!auto).then_some(automatic);
                }
            });
        });
    });
}

fn x_text(v: f64, kind: XKind) -> String {
    let text = match kind {
        XKind::Number => return format!("{v}"),
        XKind::Time => datetime::format_time(v, TimePattern::HmsMs),
        XKind::DateTime => datetime::format_date_time(v, DatePattern::Iso, TimePattern::HmsMs),
    };
    text.strip_suffix(".000").map(str::to_string).unwrap_or(text)
}

fn length_field(drag: DragValue<'_>, kind: XKind) -> DragValue<'_> {
    if kind == XKind::Number {
        drag
    } else {
        drag.custom_formatter(|v, _| length_text(v)).custom_parser(parse_x_length)
    }
}

/// A length of time given in days, in the largest unit that makes it 1 or more.
fn length_text(days: f64) -> String {
    let (unit, per_day) = [("day", 1.0), ("hour", 24.0), ("min", 1440.0)]
        .into_iter()
        .find(|(_, per_day)| days * per_day > 1.0 - 1e-9)
        .unwrap_or(("s", 86_400.0));
    let v = days * per_day;
    let rounded = (v * 1e6).round() / 1e6;
    format!("{rounded} {unit}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_custom_time_of_day_column_is_written_as_times() {
        use argos_core::format::{FormatCode, NumberFormat};
        use argos_core::{ColumnData, Designation};
        // The field of X Start for X values in a format.
        let start = |format: NumberFormat, x: [f64; 2]| {
            let mut p = Project::new();
            let book = p.add_workbook("data");
            let id = p.add_column(book, 0, Designation::X, ColumnData::numeric(x.to_vec())).unwrap();
            p.column_mut(id).unwrap().format = format;
            let y = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![1.0, 2.0])).unwrap();
            let mut o = GroupOptions::default();
            o.set_input(&p, &[y], &[]);
            x_text(x[0], o.x_kind)
        };
        let custom = |code| NumberFormat::Custom(FormatCode::new(code).unwrap());
        assert_eq!(start(NumberFormat::Time(TimePattern::Hm), [0.25, 0.5]), "06:00:00");
        assert_eq!(start(custom("THH:mm"), [0.25, 0.5]), "06:00:00");
        let day = datetime::date_value(2026, 11, 1).unwrap();
        assert_eq!(start(custom("DMMM d"), [day + 0.25, day + 1.0]), "2026-11-01 06:00:00");
        // Elapsed days, a time beyond one day and a plain number stay numbers.
        assert_eq!(start(custom("TDDD:HH"), [0.25, 0.5]), "0.25");
        assert_eq!(start(custom("THH:mm"), [0.25, 1.5]), "0.25");
        assert_eq!(start(custom("*3"), [0.25, 0.5]), "0.25");
    }

    #[test]
    fn lengths_of_time_read_back_as_they_are_written() {
        for (days, text) in [
            (1.0 / 24.0, "1 hour"),
            (2.0, "2 day"),
            (0.5, "12 hour"),
            (90.0 / 1440.0, "1.5 hour"),
            (1.0 / 1440.0, "1 min"),
            (0.25 / 86_400.0, "0.25 s"),
        ] {
            assert_eq!(length_text(days), text);
            assert!((parse_x_length(text).unwrap() - days).abs() < 1e-15, "{text}");
        }
        let v = parse_x_value("2022-02-02 01:05:30").unwrap();
        assert_eq!(x_text(v, XKind::DateTime), "2022-02-02 01:05:30");
        assert_eq!(parse_x_value(&x_text(v, XKind::DateTime)), Some(v));
        assert_eq!(x_text(0.5, XKind::Time), "12:00:00");
    }
}
