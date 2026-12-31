//! Worksheet > Conditional Formatting > Highlight Min Max, Highlight Top Bottom, Conditional
//! Highlight, Conditional Heatmap, Conditional Pareto and Conditional Outliers: the windows that add a rule to the active sheet for the selected cells (Origin's
//! `wcolorbycr` and `wcolortb`, and its Heatmap dialog). The rule is evaluated live by the grid
//! (see `argos_core::condformat`).

mod palette;
pub(crate) use palette::load as load_palette_file;

use super::frame::{DialogButton, button_row};
use super::graph_props::color_button;
use crate::buttons::{PushButton as _, push};
use argos_core::color::Color;
use argos_core::condformat::heatmap::{self, Heatmap, LevelScale, LevelStep, MiddlePosition, Mixing, Target};
use argos_core::condformat::highlight::{self, Cond, Join};
use argos_core::condformat::{self, Colours, CondFormat, CondRange, Direction, OutlierMethod, Rule};
use argos_core::datetime::{DateOrder, DatePattern, TimePattern};
use argos_core::format::{Meaning, NumberFormat};
use argos_core::graph::{Palette, PaletteMode};
use argos_core::template::{ORIGIN_COLOR_LISTS, color_list};
use argos_core::{Document, WindowId};
use eframe::egui;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CondKind {
    MinMax,
    TopBottom,
    Heatmap,
    Pareto,
    Outliers,
    Highlight,
}

/// The four modes of Highlight Top Bottom.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    TopItems,
    TopPercent,
    BottomItems,
    BottomPercent,
}

impl Mode {
    const ALL: [Mode; 4] = [Mode::TopItems, Mode::TopPercent, Mode::BottomItems, Mode::BottomPercent];

    fn from_parts(top: bool, percent: bool) -> Mode {
        match (top, percent) {
            (true, false) => Mode::TopItems,
            (true, true) => Mode::TopPercent,
            (false, false) => Mode::BottomItems,
            (false, true) => Mode::BottomPercent,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Mode::TopItems => "Top N Items",
            Mode::TopPercent => "Top N%",
            Mode::BottomItems => "Bottom N Items",
            Mode::BottomPercent => "Bottom N%",
        }
    }

    /// The same four modes as Conditional Pareto names them.
    fn pareto_label(self) -> &'static str {
        match self {
            Mode::TopItems => "Most Frequent N Items",
            Mode::TopPercent => "Most Frequent N%",
            Mode::BottomItems => "Least Frequent N Items",
            Mode::BottomPercent => "Least Frequent N%",
        }
    }

    fn parts(self) -> (bool, bool) {
        (matches!(self, Mode::TopItems | Mode::TopPercent), matches!(self, Mode::TopPercent | Mode::BottomPercent))
    }
}

/// One class of cells: whether its fill and its font colour are set, and the colours.
#[derive(Clone, Copy)]
struct ClassEdit {
    use_fill: bool,
    fill: Color,
    use_font: bool,
    font: Color,
}

impl ClassEdit {
    fn new(fill: Color, font: Color) -> Self {
        ClassEdit { use_fill: true, fill, use_font: true, font }
    }

    /// The edit of a rule's colours; a part that is off keeps `default` in its colour button.
    fn of(colours: Colours, default: (Color, Color)) -> Self {
        ClassEdit {
            use_fill: colours.fill.is_some(),
            fill: colours.fill.unwrap_or(default.0),
            use_font: colours.font.is_some(),
            font: colours.font.unwrap_or(default.1),
        }
    }

    fn colours(&self) -> Colours {
        Colours { fill: self.use_fill.then_some(self.fill), font: self.use_font.then_some(self.font) }
    }

    fn show(&mut self, ui: &mut egui::Ui, title: &str) {
        ui.label(title);
        ui.horizontal(|ui| {
            ui.checkbox(&mut self.use_fill, "Fill");
            ui.add_enabled_ui(self.use_fill, |ui| color_button(ui, &mut self.fill));
            ui.add_space(12.0);
            ui.checkbox(&mut self.use_font, "Font");
            ui.add_enabled_ui(self.use_font, |ui| color_button(ui, &mut self.font));
        });
    }
}

/// Origin's Middle Position modes of 3-Color Limited Mixing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MiddleMode {
    Percentile,
    Percent,
    Value,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ColorGeneration {
    Limited,
    ThreeColor,
    Palette,
}

fn heatmap_palette(name: &str) -> Option<Palette> {
    let (name, colors) = color_list(name)?;
    Some(Palette { colors, mode: PaletteMode::Spread, list: Some(name.to_owned()) })
}

/// The Conditional Heatmap window's settings.
struct HeatEdit {
    auto_rescale: bool,
    from: f64,
    to: f64,
    scale: LevelScale,
    by_count: bool,
    count: u32,
    increment: f64,
    use_first: bool,
    first: f64,
    target: Target,
    contrast_text: bool,
    generation: ColorGeneration,
    palette: Palette,
    palette_error: Option<String>,
    from_c: Color,
    middle_c: Color,
    to_c: Color,
    middle_mode: MiddleMode,
    middle: f64,
    flip: bool,
    use_below: bool,
    below: Color,
    use_above: bool,
    above: Color,
}

impl HeatEdit {
    fn new(extent: Option<(f64, f64)>) -> Self {
        let (from, to) = extent.unwrap_or((0.0, 1.0));
        let increment = (to - from) / f64::from(heatmap::DEFAULT_LEVELS);
        HeatEdit {
            auto_rescale: true,
            from,
            to,
            scale: LevelScale::Linear,
            by_count: true,
            count: heatmap::DEFAULT_LEVELS,
            increment: if increment > 0.0 { increment } else { 1.0 },
            use_first: false,
            first: from,
            target: Target::Fill,
            contrast_text: true,
            generation: ColorGeneration::Limited,
            palette: heatmap_palette("Default").expect("the built-in default color list"),
            palette_error: None,
            from_c: heatmap::DEFAULT_FROM,
            middle_c: heatmap::DEFAULT_MIDDLE,
            to_c: heatmap::DEFAULT_TO,
            middle_mode: MiddleMode::Percent,
            middle: 50.0,
            flip: false,
            use_below: false,
            below: condformat::MIN_FILL,
            use_above: false,
            above: condformat::MAX_FILL,
        }
    }

    /// The settings of an existing heatmap rule.
    fn of(heat: &Heatmap, extent: Option<(f64, f64)>) -> Self {
        let mut e = HeatEdit::new(extent);
        e.auto_rescale = heat.limits.is_none();
        if let Some((from, to)) = heat.limits {
            (e.from, e.to) = (from, to);
        }
        e.scale = heat.scale;
        match heat.step {
            LevelStep::Count(n) => (e.by_count, e.count) = (true, n),
            LevelStep::Increment(d) => (e.by_count, e.increment) = (false, d),
        }
        e.use_first = heat.first_level.is_some();
        e.first = heat.first_level.unwrap_or(e.from);
        e.target = heat.target;
        e.contrast_text = heat.contrast_text || heat.target == Target::Text;
        match heat.mixing {
            Mixing::Limited { from, to } => (e.from_c, e.to_c) = (from, to),
            Mixing::ThreeColor { from, middle, to, position } => {
                e.generation = ColorGeneration::ThreeColor;
                (e.from_c, e.middle_c, e.to_c) = (from, middle, to);
                (e.middle_mode, e.middle) = match position {
                    MiddlePosition::Percentile(v) => (MiddleMode::Percentile, v),
                    MiddlePosition::Percent(v) => (MiddleMode::Percent, v),
                    MiddlePosition::Value(v) => (MiddleMode::Value, v),
                };
            }
            Mixing::Palette(ref palette) => {
                e.generation = ColorGeneration::Palette;
                e.palette = palette.clone();
            }
        }
        e.flip = heat.flip;
        e.use_below = heat.below.is_some();
        e.below = heat.below.unwrap_or(e.below);
        e.use_above = heat.above.is_some();
        e.above = heat.above.unwrap_or(e.above);
        e
    }

    fn rule(&self) -> Heatmap {
        let position = match self.middle_mode {
            MiddleMode::Percentile => MiddlePosition::Percentile(self.middle),
            MiddleMode::Percent => MiddlePosition::Percent(self.middle),
            MiddleMode::Value => MiddlePosition::Value(self.middle),
        };
        Heatmap {
            limits: (!self.auto_rescale).then_some((self.from, self.to)),
            scale: self.scale,
            step: if self.by_count { LevelStep::Count(self.count) } else { LevelStep::Increment(self.increment) },
            first_level: self.use_first.then_some(self.first),
            target: self.target,
            contrast_text: self.contrast_text && self.target == Target::Fill,
            mixing: match self.generation {
                ColorGeneration::Limited => Mixing::Limited { from: self.from_c, to: self.to_c },
                ColorGeneration::ThreeColor => {
                    Mixing::ThreeColor { from: self.from_c, middle: self.middle_c, to: self.to_c, position }
                }
                ColorGeneration::Palette => Mixing::Palette(self.palette.clone()),
            },
            flip: self.flip,
            below: (!self.auto_rescale && self.use_below).then_some(self.below),
            above: (!self.auto_rescale && self.use_above).then_some(self.above),
        }
    }

    fn load_palette(&mut self, path: &std::path::Path) {
        match load_palette_file(path) {
            Ok(palette) => {
                self.palette = palette;
                self.palette_error = None;
            }
            Err(error) => self.palette_error = Some(error),
        }
    }

    fn show(&mut self, ui: &mut egui::Ui, extent: Option<(f64, f64)>) {
        ui.strong("Level");
        ui.checkbox(&mut self.auto_rescale, "Auto Rescale");
        ui.add_enabled_ui(!self.auto_rescale, |ui| {
            ui.horizontal(|ui| {
                ui.label("From");
                ui.add(egui::DragValue::new(&mut self.from).speed(0.1));
                ui.label("To");
                ui.add(egui::DragValue::new(&mut self.to).speed(0.1));
                if ui.add_enabled(extent.is_some(), push(egui::Button::new("Find Min/Max"))).clicked()
                    && let Some((lo, hi)) = extent
                {
                    (self.from, self.to) = (lo, hi);
                }
            });
        });
        ui.horizontal(|ui| {
            ui.label("Type");
            let name = |s: LevelScale| match s {
                LevelScale::Linear => "Linear",
                LevelScale::Log10 => "Log10",
            };
            egui::ComboBox::from_id_salt("heat_scale").selected_text(name(self.scale)).show_ui(ui, |ui| {
                for s in [LevelScale::Linear, LevelScale::Log10] {
                    ui.selectable_value(&mut self.scale, s, name(s));
                }
            });
        });
        ui.horizontal(|ui| {
            ui.radio_value(&mut self.by_count, false, "By Increment");
            ui.radio_value(&mut self.by_count, true, "By Count");
            if self.by_count {
                ui.add(egui::DragValue::new(&mut self.count).range(1..=heatmap::MAX_LEVELS as u32));
            } else {
                ui.add(egui::DragValue::new(&mut self.increment).range(f64::MIN_POSITIVE..=f64::MAX).speed(0.01));
            }
        });
        ui.horizontal(|ui| {
            ui.checkbox(&mut self.use_first, "First Level");
            ui.add_enabled(self.use_first, egui::DragValue::new(&mut self.first).speed(0.1));
        });
        ui.add_space(6.0);
        ui.strong("Colors");
        ui.horizontal(|ui| {
            ui.label("Format Type");
            ui.radio_value(&mut self.target, Target::Fill, "Fill Background");
            ui.radio_value(&mut self.target, Target::Text, "Color Text");
        });
        ui.add_enabled(
            self.target == Target::Fill,
            egui::Checkbox::new(&mut self.contrast_text, "Contrast Color for Text"),
        );
        ui.label("Color Generation");
        ui.radio_value(&mut self.generation, ColorGeneration::Limited, "Limited Mixing");
        ui.radio_value(&mut self.generation, ColorGeneration::ThreeColor, "3-Color Limited Mixing");
        ui.add_enabled(false, egui::RadioButton::new(false, "Introducing Other Colors in Mixing"));
        ui.radio_value(&mut self.generation, ColorGeneration::Palette, "Load Palette");
        if self.generation == ColorGeneration::Palette {
            ui.horizontal(|ui| {
                ui.menu_button("Select Palette", |ui| {
                    let names = std::iter::once("Default").chain(ORIGIN_COLOR_LISTS.iter().map(|(name, _)| *name));
                    for name in names {
                        if ui.selectable_label(self.palette.list.as_deref() == Some(name), name).clicked()
                            && let Some(palette) = heatmap_palette(name)
                        {
                            self.palette = palette;
                            self.palette_error = None;
                            ui.close();
                        }
                    }
                    ui.separator();
                    if ui.push_button("Load JASC Palette...").clicked() {
                        ui.close();
                        if let Some(path) = crate::file_dialog::FileDialog::new()
                            .set_title("Load JASC Palette")
                            .add_filter("JASC palette", &["pal", "PAL"])
                            .pick_file()
                        {
                            self.load_palette(&path);
                        }
                    }
                    if ui.push_button("Load Adobe ACT Palette...").clicked() {
                        ui.close();
                        if let Some(path) = crate::file_dialog::FileDialog::new()
                            .set_title("Load Adobe ACT Palette")
                            .add_filter("Adobe Color Table", &["act", "ACT"])
                            .pick_file()
                        {
                            self.load_palette(&path);
                        }
                    }
                    if ui.push_button("Load Microsoft PAL Palette...").clicked() {
                        ui.close();
                        if let Some(path) = crate::file_dialog::FileDialog::new()
                            .set_title("Load Microsoft PAL Palette")
                            .add_filter("Microsoft RIFF PAL", &["pal", "PAL"])
                            .pick_file()
                        {
                            self.load_palette(&path);
                        }
                    }
                });
                ui.label(self.palette.list.as_deref().unwrap_or("Custom"));
            });
            if let Some(error) = &self.palette_error {
                ui.colored_label(ui.visuals().error_fg_color, error);
            }
        } else {
            ui.horizontal(|ui| {
                ui.label("From");
                color_button(ui, &mut self.from_c);
                ui.add_enabled_ui(self.generation == ColorGeneration::ThreeColor, |ui| {
                    ui.label("Middle");
                    color_button(ui, &mut self.middle_c);
                });
                ui.label("To");
                color_button(ui, &mut self.to_c);
            });
        }
        if self.generation == ColorGeneration::ThreeColor {
            ui.horizontal(|ui| {
                ui.label("Middle Position");
                let name = |m: MiddleMode| match m {
                    MiddleMode::Percentile => "By Percentile",
                    MiddleMode::Percent => "By Percent",
                    MiddleMode::Value => "By Value",
                };
                egui::ComboBox::from_id_salt("heat_middle").selected_text(name(self.middle_mode)).show_ui(ui, |ui| {
                    for m in [MiddleMode::Percentile, MiddleMode::Percent, MiddleMode::Value] {
                        ui.selectable_value(&mut self.middle_mode, m, name(m));
                    }
                });
                ui.add(egui::DragValue::new(&mut self.middle).speed(0.5));
            });
        }
        ui.checkbox(&mut self.flip, "Flip");
        ui.add_enabled_ui(!self.auto_rescale, |ui| {
            ui.horizontal(|ui| {
                ui.checkbox(&mut self.use_below, "Below");
                ui.add_enabled_ui(self.use_below, |ui| color_button(ui, &mut self.below));
                ui.add_space(12.0);
                ui.checkbox(&mut self.use_above, "Above");
                ui.add_enabled_ui(self.use_above, |ui| color_button(ui, &mut self.above));
            });
        });
    }
}

/// A number as the windows write it (`10`, `1.5`).
fn num(v: f64) -> String {
    format!("{v}")
}

/// What a rule does, in a few words (the Rule column of the Conditional Format Manager).
pub fn rule_text(rule: &Rule, dates: Option<NumberFormat>) -> String {
    match rule {
        Rule::MinMax { dir: Direction::RowWise, .. } => "Highlight Min Max, row-wise".into(),
        Rule::MinMax { dir: Direction::ColumnWise, .. } => "Highlight Min Max, column-wise".into(),
        Rule::TopBottom { top, n, percent, .. } => Mode::from_parts(*top, *percent).label().replacen('N', &num(*n), 1),
        Rule::Pareto { most, n, percent, .. } => {
            Mode::from_parts(*most, *percent).pareto_label().replacen(" N", &format!(" {}", num(*n)), 1)
        }
        Rule::Heatmap(heat) => match heat.step {
            LevelStep::Count(n) => format!("Heatmap, {n} levels"),
            LevelStep::Increment(d) => format!("Heatmap, increment {}", num(d)),
        },
        Rule::Outliers { method: OutlierMethod::Iqr, coef, .. } => format!("Outliers, IQR x {}", num(*coef)),
        Rule::Highlight { first, second, extend, .. } => {
            let mut text = format!("Highlight {}", cond_text(first, dates));
            if let Some((join, c)) = second {
                text += if *join == Join::And { " and " } else { " or " };
                text += &cond_text(c, dates);
            }
            if *extend {
                text += ", whole row";
            }
            text
        }
        Rule::Outliers { method: OutlierMethod::Sd, coef, .. } => format!("Outliers, SD x {}", num(*coef)),
    }
}

/// A rule's cells in words: the columns' short names in sheet order and the rows (1-based), for
/// example `B, C; rows 1 to end`.
pub fn range_text(sheet: &argos_core::Worksheet, range: &CondRange) -> String {
    let names: Vec<&str> =
        sheet.columns.iter().filter(|c| range.columns.contains(&c.id)).map(|c| c.short_name.as_str()).collect();
    let last = range.last_row.map_or_else(|| "end".to_string(), |l| (l + 1).to_string());
    format!("{}; rows {} to {}", names.join(", "), range.first_row + 1, last)
}

/// Origin's condition names (`wcolor`'s `cond1` codes 0 to 8), in its order.
const COND_NAMES: [&str; 9] = [
    "Equal to",
    "Not equal to",
    "Greater than",
    "Greater than or equal to",
    "Less than",
    "Less than or equal to",
    "Between",
    "Text that contains",
    "Custom",
];

/// Origin's condition names for Date/Time columns: codes 2 to 5 read after, on or after, before
/// and on or before (the other names are those of [`COND_NAMES`]).
const DATE_COND_NAMES: [&str; 9] = [
    "Equal to",
    "Not equal to",
    "After",
    "On or after",
    "Before",
    "On or before",
    "Between",
    "Text that contains",
    "Custom",
];

fn cond_names(dates: bool) -> &'static [&'static str; 9] {
    if dates { &DATE_COND_NAMES } else { &COND_NAMES }
}

/// The date format of a range whose columns are all Date/Time columns (the first column's format
/// writes and reads the values of its conditions), else None.
pub fn date_format(sheet: &argos_core::Worksheet, range: &CondRange) -> Option<NumberFormat> {
    let columns: Vec<_> = sheet.columns.iter().filter(|c| range.columns.contains(&c.id)).collect();
    let first = columns.first()?.format;
    columns.iter().all(|c| c.format.is_date_time()).then_some(first)
}

/// The number a date column's typed text stands for, read in the column's own layout: day first
/// for the day-first formats, the digits of yymmdd, HHmm, HHmmss and HH, and mm:ss with the hour
/// the value had. Text left as it was shown keeps the stored number. Otherwise a number is itself,
/// and anything else is read as a date.
fn date_value(text: &str, shown: &str, value: f64, format: NumberFormat) -> Option<f64> {
    if text == shown {
        return Some(value);
    }
    let t = text.trim();
    let order = if day_first(format) { DateOrder::Dmy } else { DateOrder::Mdy };
    let read = |t: &str| argos_core::datetime::parse(t, order).map(|p| p.value);
    match standard(format) {
        NumberFormat::Date(DatePattern::Yymmdd) | NumberFormat::DateTime(DatePattern::Yymmdd, _) if digits(t, 6) => {
            return yymmdd(t);
        }
        NumberFormat::Time(TimePattern::Hhmm) if digits(t, 4) => return clock_digits(t),
        NumberFormat::Time(TimePattern::Hhmmss) if digits(t, 6) => return clock_digits(t),
        NumberFormat::Time(TimePattern::H) if digits(t, 1) || digits(t, 2) => return clock_digits(t),
        NumberFormat::Time(TimePattern::Ms | TimePattern::MsCs) => {
            if let Some(v) = minutes_seconds(t, value) {
                return Some(v);
            }
        }
        NumberFormat::DateTime(date, time) => {
            let compact = date == DatePattern::Yymmdd;
            let split = if compact { t.split_once(' ') } else { t.rsplit_once(' ') };
            if let Some((day, clock)) = split {
                let day = if compact && digits(day, 6) { yymmdd(day) } else { read(day) };
                let clock = match time {
                    TimePattern::Hhmm if digits(clock, 4) => clock_digits(clock),
                    TimePattern::Hhmmss if digits(clock, 6) => clock_digits(clock),
                    TimePattern::H if digits(clock, 1) || digits(clock, 2) => clock_digits(clock),
                    TimePattern::Ms | TimePattern::MsCs => {
                        minutes_seconds(clock, value.rem_euclid(1.0)).or_else(|| read(clock))
                    }
                    _ => read(clock),
                };
                // A date and a time of day, not two times.
                if let (Some(day), Some(clock)) = (day.filter(|d| *d >= 1.0), clock.filter(|c| (0.0..1.0).contains(c)))
                {
                    return Some(day + clock);
                }
            }
        }
        _ => {}
    }
    t.parse::<f64>().ok().filter(|v| v.is_finite()).or_else(|| read(t))
}

/// Whether the format writes the day's number before the month's (asked of 22 November 2033, so
/// custom formats answer too).
fn day_first(format: NumberFormat) -> bool {
    let shown = argos_core::datetime::date_value(2033, 11, 22).map(|v| format.format(v)).unwrap_or_default();
    matches!((shown.find("22"), shown.find("11")), (Some(day), Some(month)) if day < month)
}

/// The standard format that writes the same text as a custom one (`yyMMdd`, `HHmm`), else the
/// format itself.
fn standard(format: NumberFormat) -> NumberFormat {
    if !matches!(format, NumberFormat::Custom(_)) {
        return format;
    }
    // 22 November 2033, 13:45:10.25.
    let clock = 49_510.25 / 86_400.0;
    let day = argos_core::datetime::date_value(2033, 11, 22).unwrap_or_default();
    let same = |f: &NumberFormat, v: f64| f.format(v) == format.format(v);
    let time = || TimePattern::ALL.into_iter().map(NumberFormat::Time).find(|f| same(f, clock));
    let date = || DatePattern::ALL.into_iter().map(NumberFormat::Date).find(|f| same(f, day));
    let both = || {
        DatePattern::ALL
            .into_iter()
            .flat_map(|d| TimePattern::ALL.map(|t| NumberFormat::DateTime(d, t)))
            .find(|f| same(f, day + clock))
    };
    match format.meaning() {
        Meaning::Time { .. } => time(),
        Meaning::Date => date(),
        Meaning::DateTime => both(),
        _ => None,
    }
    .unwrap_or(format)
}

/// True for exactly `n` digits.
fn digits(t: &str, n: usize) -> bool {
    t.len() == n && t.bytes().all(|b| b.is_ascii_digit())
}

/// The date of six digits yymmdd, the year as the date reader has it.
fn yymmdd(t: &str) -> Option<f64> {
    let year = argos_core::datetime::year_of(&t[..2])?;
    argos_core::datetime::date_value(year, t[2..4].parse().ok()?, t[4..].parse().ok()?)
}

/// The time of the digits H, HH, HHmm or HHmmss. The hours may pass 23, as those columns show them.
fn clock_digits(t: &str) -> Option<f64> {
    let field = |at: usize| t.get(at..at + 2).map_or(Some(0), |f| f.parse::<u32>().ok());
    let hours: u32 = t.get(..2).unwrap_or(t).parse().ok()?;
    let (minutes, seconds) = (field(2)?, field(4)?);
    (minutes < 60 && seconds < 60).then(|| f64::from(hours * 3600 + minutes * 60 + seconds) / 86_400.0)
}

/// `mm:ss` (or `mm:ss.cs`) typed in an mm:ss column: the minutes and seconds of the value's hour.
fn minutes_seconds(t: &str, value: f64) -> Option<f64> {
    let (mm, ss) = t.split_once(':')?;
    let minutes: u32 = mm.parse().ok().filter(|m| mm.len() <= 2 && *m < 60)?;
    let seconds: f64 = ss.parse().ok().filter(|s: &f64| (0.0..60.0).contains(s))?;
    // A whole hour in a date number can lie a rounding below itself: add less than 4 ms.
    let hour = if value.is_finite() { (value * 24.0 + 1e-6).floor() / 24.0 } else { 0.0 };
    Some(hour + (f64::from(minutes) * 60.0 + seconds) / 86_400.0)
}

/// One condition of Conditional Highlight being edited.
struct CondEdit {
    /// Index into [`COND_NAMES`] (or [`DATE_COND_NAMES`]).
    kind: usize,
    /// The value, and Between's upper value (Origin's defaults 0 and 1).
    a: f64,
    b: f64,
    /// On a Date/Time range: the values as typed, and as they were shown when the window opened.
    a_text: String,
    b_text: String,
    a_shown: String,
    b_shown: String,
    text: String,
    custom: String,
}

impl CondEdit {
    /// A new condition: Origin's 0 and 1, or on a date range (`seed`) the range's earliest and
    /// latest dates, since 0 is no useful date.
    fn new(seed: Option<(f64, f64)>) -> Self {
        let (a, b) = seed.unwrap_or((0.0, 1.0));
        CondEdit {
            kind: 0,
            a,
            b,
            a_text: String::new(),
            b_text: String::new(),
            a_shown: String::new(),
            b_shown: String::new(),
            text: String::new(),
            custom: String::new(),
        }
    }

    /// Fills in the date texts of the values when the range is dates (`format` as its date format).
    fn dated(mut self, format: Option<NumberFormat>) -> Self {
        if let Some(f) = format {
            self.a_text = f.format(self.a);
            self.a_shown = self.a_text.clone();
            self.b_text = f.format(self.b);
            self.b_shown = self.b_text.clone();
        }
        self
    }

    fn of(c: &Cond, seed: Option<(f64, f64)>) -> Self {
        let mut e = CondEdit::new(seed);
        (e.kind, e.a) = match c {
            Cond::Equal(v) => (0, *v),
            Cond::NotEqual(v) => (1, *v),
            Cond::Greater(v) => (2, *v),
            Cond::GreaterOrEqual(v) => (3, *v),
            Cond::Less(v) => (4, *v),
            Cond::LessOrEqual(v) => (5, *v),
            Cond::Between(a, b) => {
                e.b = *b;
                (6, *a)
            }
            Cond::Contains(t) => {
                e.text = t.clone();
                (7, e.a)
            }
            Cond::Custom(t) => {
                e.custom = t.clone();
                (8, e.a)
            }
        };
        e
    }

    /// The values of a value condition: on a Date/Time range the typed dates, else the numbers.
    fn values(&self, dates: Option<NumberFormat>) -> Result<(f64, f64), String> {
        let Some(format) = dates.filter(|_| (0..=6).contains(&self.kind)) else {
            return Ok((self.a, self.b));
        };
        let a = date_value(&self.a_text, &self.a_shown, self.a, format).ok_or(DATE_PROBLEM)?;
        let b = if self.kind == 6 {
            date_value(&self.b_text, &self.b_shown, self.b, format).ok_or(DATE_PROBLEM)?
        } else {
            self.b
        };
        Ok((a, b))
    }

    fn cond(&self, dates: Option<NumberFormat>) -> Cond {
        // OK builds the rule only once problem() found the values usable.
        let (a, b) = self.values(dates).unwrap_or((self.a, self.b));
        match self.kind {
            0 => Cond::Equal(a),
            1 => Cond::NotEqual(a),
            2 => Cond::Greater(a),
            3 => Cond::GreaterOrEqual(a),
            4 => Cond::Less(a),
            5 => Cond::LessOrEqual(a),
            6 => Cond::Between(a, b),
            7 => Cond::Contains(self.text.clone()),
            _ => Cond::Custom(self.custom.trim().to_string()),
        }
    }

    fn show(&mut self, ui: &mut egui::Ui, id: &str, dates: bool) {
        ui.horizontal(|ui| {
            let names = cond_names(dates);
            egui::ComboBox::from_id_salt(id).selected_text(names[self.kind]).width(170.0).show_ui(ui, |ui| {
                for (i, name) in names.iter().enumerate() {
                    ui.selectable_value(&mut self.kind, i, *name);
                }
            });
            match self.kind {
                0..=6 if dates => {
                    ui.add(egui::TextEdit::singleline(&mut self.a_text).desired_width(140.0));
                    if self.kind == 6 {
                        ui.label("and");
                        ui.add(egui::TextEdit::singleline(&mut self.b_text).desired_width(140.0));
                    }
                }
                0..=5 => {
                    ui.add(egui::DragValue::new(&mut self.a).speed(0.1));
                }
                6 => {
                    ui.add(egui::DragValue::new(&mut self.a).speed(0.1));
                    ui.label("and");
                    ui.add(egui::DragValue::new(&mut self.b).speed(0.1));
                }
                7 => {
                    ui.add(egui::TextEdit::singleline(&mut self.text).desired_width(140.0));
                }
                _ => {
                    ui.add(egui::TextEdit::singleline(&mut self.custom).desired_width(140.0).hint_text("x > 0"));
                }
            }
        });
    }

    /// Why the condition cannot be used, if it cannot.
    fn problem(&self, dates: Option<NumberFormat>) -> Option<String> {
        match self.kind {
            7 if self.text.is_empty() => Some("Type the text the cells contain".into()),
            8 => highlight::check_custom(self.custom.trim()).err().map(|e| format!("Custom: {e}")),
            _ => self.values(dates).err(),
        }
    }
}

/// What a Date/Time condition needs when its text is not a date.
const DATE_PROBLEM: &str = "Type a date such as 2024-01-31";

/// A condition in a few words (`greater than 1`, `between 0 and 1`; `after 2024-01-05` on dates).
fn cond_text(c: &Cond, dates: Option<NumberFormat>) -> String {
    let e = CondEdit::of(c, None);
    let name = cond_names(dates.is_some())[e.kind].to_lowercase();
    let value = |v: f64| match dates {
        Some(f) => f.format(v),
        None => num(v),
    };
    match c {
        Cond::Between(a, b) => format!("{name} {} and {}", value(*a), value(*b)),
        Cond::Contains(t) => format!("{name} \"{t}\""),
        Cond::Custom(t) => format!("custom: {t}"),
        _ => format!("{name} {}", value(e.a)),
    }
}

/// The smallest and largest number in the range's cells (masked and text cells left out).
fn range_extent(doc: &Document, book: WindowId, sheet: usize, range: &CondRange) -> Option<(f64, f64)> {
    let s = doc.project().workbook(book)?.sheets.get(sheet)?;
    let rows = s.row_count();
    let last = range.last_row.map_or(rows, |l| l.saturating_add(1)).min(rows);
    let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
    for c in s.columns.iter().filter(|c| range.columns.contains(&c.id)) {
        let Some(v) = c.numeric() else { continue };
        let mask = c.active_mask();
        for r in range.first_row.min(last)..last {
            if let Some(x) = v.get(r).copied().filter(|x| x.is_finite())
                && !mask.is_some_and(|m| m.contains(&r))
            {
                lo = lo.min(x);
                hi = hi.max(x);
            }
        }
    }
    (lo <= hi).then_some((lo, hi))
}

pub struct CondFormatDialog {
    pub book: WindowId,
    sheet: usize,
    kind: CondKind,
    range: CondRange,
    name: String,
    dir: Direction,
    max: ClassEdit,
    min: ClassEdit,
    mode: Mode,
    n: f64,
    hit: ClassEdit,
    heat: HeatEdit,
    extent: Option<(f64, f64)>,
    method: OutlierMethod,
    coef: f64,
    /// Conditional Format Manager > Edit Rule: the rule's place in the list and the rule as it was,
    /// so OK replaces it in place, and does nothing when the list has changed meanwhile.
    editing: Option<(usize, CondFormat)>,
    first: CondEdit,
    /// Origin's Join: `None`, or And/Or with a second condition.
    join: Option<Join>,
    second: CondEdit,
    /// Why OK did not close the window.
    problem: Option<String>,
    /// Conditional Highlight's Color Whole Row: a match colours its row in every column.
    extend: bool,
    /// The date format when every column of the range is Date/Time: the conditions then read
    /// and show dates.
    dates: Option<NumberFormat>,
}

impl CondFormatDialog {
    pub fn new(doc: &Document, book: WindowId, kind: CondKind, range: CondRange) -> Option<Self> {
        let b = doc.project().workbook(book)?;
        let sheet = b.active_sheet.min(b.sheets.len().checked_sub(1)?);
        let name = condformat::default_name(&b.sheets[sheet], &range);
        let extent = range_extent(doc, book, sheet, &range);
        let dates = date_format(&b.sheets[sheet], &range);
        // A new date condition starts from the range's earliest and latest dates.
        let seed = if dates.is_some() { extent } else { None };
        Some(CondFormatDialog {
            book,
            sheet,
            kind,
            range,
            name,
            dir: Direction::RowWise,
            max: ClassEdit::new(condformat::MAX_FILL, condformat::MAX_FONT),
            min: ClassEdit::new(condformat::MIN_FILL, condformat::MIN_FONT),
            mode: Mode::TopItems,
            n: condformat::DEFAULT_N,
            hit: ClassEdit::new(condformat::TOP_FILL, condformat::TOP_FONT),
            heat: HeatEdit::new(extent),
            extent,
            method: OutlierMethod::Iqr,
            coef: condformat::rank::DEFAULT_COEF,
            editing: None,
            first: CondEdit::new(seed).dated(dates),
            join: None,
            second: CondEdit::new(seed).dated(dates),
            problem: None,
            extend: false,
            dates,
        })
    }

    /// The window of an existing rule (sheet `sheet`, place `index`), filled with its settings.
    pub fn edit(doc: &Document, book: WindowId, sheet: usize, index: usize) -> Option<Self> {
        let original = doc.project().workbook(book)?.sheets.get(sheet)?.cond_formats.get(index)?.clone();
        let kind = match original.rule {
            Rule::MinMax { .. } => CondKind::MinMax,
            Rule::TopBottom { .. } => CondKind::TopBottom,
            Rule::Heatmap(_) => CondKind::Heatmap,
            Rule::Pareto { .. } => CondKind::Pareto,
            Rule::Outliers { .. } => CondKind::Outliers,
            Rule::Highlight { .. } => CondKind::Highlight,
        };
        let mut d = CondFormatDialog::new(doc, book, kind, original.range.clone())?;
        d.sheet = sheet;
        d.extent = range_extent(doc, book, sheet, &original.range);
        d.dates = date_format(doc.project().workbook(book)?.sheets.get(sheet)?, &original.range);
        d.name = original.name.clone();
        let top = (condformat::TOP_FILL, condformat::TOP_FONT);
        let bottom = (condformat::BOTTOM_FILL, condformat::BOTTOM_FONT);
        match &original.rule {
            Rule::MinMax { dir, max, min } => {
                d.dir = *dir;
                d.max = ClassEdit::of(*max, (condformat::MAX_FILL, condformat::MAX_FONT));
                d.min = ClassEdit::of(*min, (condformat::MIN_FILL, condformat::MIN_FONT));
            }
            Rule::TopBottom { top: t, n, percent, colours } | Rule::Pareto { most: t, n, percent, colours } => {
                d.mode = Mode::from_parts(*t, *percent);
                d.n = *n;
                d.hit = ClassEdit::of(*colours, if *t { top } else { bottom });
            }
            Rule::Heatmap(heat) => d.heat = HeatEdit::of(heat, d.extent),
            Rule::Highlight { first, second, colours, extend } => {
                d.extend = *extend;
                let seed = if d.dates.is_some() { d.extent } else { None };
                d.first = CondEdit::of(first, seed).dated(d.dates);
                // Also without a second condition: `new` seeded it from the active sheet, which may be another.
                d.second = second.as_ref().map_or_else(|| CondEdit::new(seed), |(_, c)| CondEdit::of(c, seed));
                d.second = d.second.dated(d.dates);
                d.join = second.as_ref().map(|(join, _)| *join);
                d.hit = ClassEdit::of(*colours, top);
            }
            Rule::Outliers { method, coef, colours } => {
                d.method = *method;
                d.coef = *coef;
                d.hit = ClassEdit::of(*colours, top);
            }
        }
        d.editing = Some((index, original));
        Some(d)
    }

    fn rule(&self) -> Rule {
        let dates = self.dates;
        match self.kind {
            CondKind::MinMax => Rule::MinMax { dir: self.dir, max: self.max.colours(), min: self.min.colours() },
            CondKind::TopBottom => {
                let (top, percent) = self.mode.parts();
                Rule::TopBottom { top, n: self.n, percent, colours: self.hit.colours() }
            }
            CondKind::Heatmap => Rule::Heatmap(self.heat.rule()),
            CondKind::Pareto => {
                let (most, percent) = self.mode.parts();
                Rule::Pareto { most, n: self.n, percent, colours: self.hit.colours() }
            }
            CondKind::Outliers => Rule::Outliers { method: self.method, coef: self.coef, colours: self.hit.colours() },
            CondKind::Highlight => Rule::Highlight {
                first: self.first.cond(dates),
                second: self.join.map(|j| (j, self.second.cond(dates))),
                colours: self.hit.colours(),
                extend: self.extend,
            },
        }
    }

    /// Switches the default top colours to the bottom ones (and back) when the mode changes
    /// between top and bottom, unless the colours were changed.
    fn follow_default_colours(&mut self, before: Mode) {
        if self.mode == before || self.mode.parts().0 == before.parts().0 {
            return;
        }
        let pair = |top: bool| {
            if top {
                (condformat::TOP_FILL, condformat::TOP_FONT)
            } else {
                (condformat::BOTTOM_FILL, condformat::BOTTOM_FONT)
            }
        };
        let was = pair(before.parts().0);
        if self.hit.fill == was.0 && self.hit.font == was.1 {
            let now = pair(self.mode.parts().0);
            self.hit = ClassEdit::new(now.0, now.1);
        }
    }

    /// Why the conditions of Conditional Highlight cannot be used, if they cannot.
    fn highlight_problem(&self) -> Option<String> {
        let dates = self.dates;
        self.first.problem(dates).or_else(|| self.join.and_then(|_| self.second.problem(dates)))
    }

    /// Draws the window; false when it closed.
    pub fn show(&mut self, ctx: &egui::Context, doc: &mut Document) -> bool {
        if doc.project().workbook(self.book).and_then(|b| b.sheets.get(self.sheet)).is_none() {
            return false;
        }
        let title = match self.kind {
            CondKind::MinMax => "Highlight Min Max",
            CondKind::TopBottom => "Highlight Top Bottom",
            CondKind::Heatmap => "Conditional Heatmap",
            CondKind::Pareto => "Conditional Pareto",
            CondKind::Outliers => "Conditional Outliers",
            CondKind::Highlight => "Conditional Highlight",
        };
        let dates = self.dates.is_some();
        let mut open = true;
        let mut pressed = None;
        egui::Window::new(title)
            .id(egui::Id::new("cond_format"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label("Name");
                    ui.add(egui::TextEdit::singleline(&mut self.name).desired_width(160.0));
                });
                ui.add_space(4.0);
                match self.kind {
                    CondKind::MinMax => {
                        ui.horizontal(|ui| {
                            ui.label("Direction");
                            ui.radio_value(&mut self.dir, Direction::RowWise, "Row-wise");
                            ui.radio_value(&mut self.dir, Direction::ColumnWise, "Column-wise");
                        });
                        ui.add_space(4.0);
                        self.max.show(ui, "Maximum");
                        self.min.show(ui, "Minimum");
                    }
                    CondKind::TopBottom => {
                        ui.horizontal(|ui| {
                            ui.label("Mode");
                            let before = self.mode;
                            egui::ComboBox::from_id_salt("cond_mode").selected_text(self.mode.label()).show_ui(
                                ui,
                                |ui| {
                                    for m in Mode::ALL {
                                        ui.selectable_value(&mut self.mode, m, m.label());
                                    }
                                },
                            );
                            // The default colours follow top or bottom until they are changed.
                            self.follow_default_colours(before);
                        });
                        ui.horizontal(|ui| {
                            ui.label("N");
                            ui.add(egui::DragValue::new(&mut self.n).range(0.0..=1.0e9).speed(0.1));
                            ui.weak(if self.mode.parts().1 { "percent of the numbers" } else { "items" });
                        });
                        ui.add_space(4.0);
                        self.hit.show(ui, "Highlighted cells");
                        ui.weak("Each column of the selection is ranked on its own.");
                    }
                    CondKind::Heatmap => self.heat.show(ui, self.extent),
                    CondKind::Pareto => {
                        ui.horizontal(|ui| {
                            ui.label("Rule");
                            let before = self.mode;
                            egui::ComboBox::from_id_salt("cond_pareto")
                                .selected_text(self.mode.pareto_label())
                                .show_ui(ui, |ui| {
                                    for m in Mode::ALL {
                                        ui.selectable_value(&mut self.mode, m, m.pareto_label());
                                    }
                                });
                            self.follow_default_colours(before);
                        });
                        ui.horizontal(|ui| {
                            ui.label("N");
                            ui.add(egui::DragValue::new(&mut self.n).range(0.0..=1.0e9).speed(0.1));
                            ui.weak(if self.mode.parts().1 { "percent of the cells" } else { "items" });
                        });
                        ui.add_space(4.0);
                        self.hit.show(ui, "Highlighted cells");
                        ui.weak("Items are counted over the whole selection, text included.");
                    }
                    CondKind::Highlight => {
                        ui.label("Condition");
                        self.first.show(ui, "cond_first", dates);
                        ui.horizontal(|ui| {
                            ui.label("Join");
                            let name = |j: Option<Join>| match j {
                                None => "None",
                                Some(Join::And) => "And",
                                Some(Join::Or) => "Or",
                            };
                            egui::ComboBox::from_id_salt("cond_join").selected_text(name(self.join)).show_ui(
                                ui,
                                |ui| {
                                    for j in [None, Some(Join::And), Some(Join::Or)] {
                                        ui.selectable_value(&mut self.join, j, name(j));
                                    }
                                },
                            );
                        });
                        if self.join.is_some() {
                            self.second.show(ui, "cond_second", dates);
                        }
                        ui.add_space(4.0);
                        self.hit.show(ui, "Highlighted cells");
                        ui.checkbox(&mut self.extend, "Color Whole Row");
                        ui.weak("Custom: an expression in x, the cell's value, e.g. x > 0 && x < 1.");
                        if let Some(p) = &self.problem {
                            ui.colored_label(egui::Color32::from_rgb(200, 40, 40), p);
                        }
                    }
                    CondKind::Outliers => {
                        ui.horizontal(|ui| {
                            ui.radio_value(&mut self.method, OutlierMethod::Iqr, "IQR");
                            ui.radio_value(&mut self.method, OutlierMethod::Sd, "SD");
                        });
                        ui.horizontal(|ui| {
                            ui.label("Coef");
                            egui::ComboBox::from_id_salt("cond_coef").selected_text(format!("{}", self.coef)).show_ui(
                                ui,
                                |ui| {
                                    for c in [1.0, 1.5, 2.0, 3.0] {
                                        ui.selectable_value(&mut self.coef, c, format!("{c}"));
                                    }
                                },
                            );
                            ui.add(egui::DragValue::new(&mut self.coef).range(0.0..=1.0e6).speed(0.05));
                        });
                        ui.add_space(4.0);
                        self.hit.show(ui, "Outliers");
                        ui.weak("Each column of the selection is checked on its own, as one box of a box chart.");
                    }
                }
                ui.add_space(6.0);
                pressed = button_row(ui, false);
            });
        match pressed {
            Some(DialogButton::Ok) if self.kind == CondKind::Highlight && self.highlight_problem().is_some() => {
                self.problem = self.highlight_problem();
            }
            Some(DialogButton::Ok) => {
                let (book, sheet) = (self.book, self.sheet);
                let range = self.range.clone();
                let rule = self.rule();
                let name = self.name.trim().to_string();
                let label = match self.kind {
                    CondKind::MinMax => "Highlight min max",
                    CondKind::TopBottom => "Highlight top bottom",
                    CondKind::Heatmap => "Conditional heatmap",
                    CondKind::Pareto => "Conditional pareto",
                    CondKind::Outliers => "Conditional outliers",
                    CondKind::Highlight => "Conditional highlight",
                };
                if let Some((index, original)) = self.editing.take() {
                    let current = doc.project().workbook(book).and_then(|b| b.sheets.get(sheet));
                    if current.and_then(|s| s.cond_formats.get(index)) != Some(&original) {
                        return false;
                    }
                    let mut edited = CondFormat { rule, ..original };
                    if !name.is_empty() {
                        edited.name = name;
                    }
                    if current.and_then(|s| s.cond_formats.get(index)) != Some(&edited) {
                        doc.apply("Edit conditional format", |p| {
                            if let Some(slot) = p
                                .workbook_mut(book)
                                .and_then(|b| b.sheets.get_mut(sheet))
                                .and_then(|s| s.cond_formats.get_mut(index))
                            {
                                *slot = edited;
                            }
                        });
                    }
                    return false;
                }
                doc.apply(label, |p| {
                    if let Some(s) = p.workbook_mut(book).and_then(|b| b.sheets.get_mut(sheet)) {
                        let mut rule = CondFormat::new(s, range, rule);
                        if !name.is_empty() {
                            rule.name = name;
                        }
                        // The newest rule goes on top, so it wins where rules overlap.
                        s.cond_formats.insert(0, rule);
                    }
                });
                return false;
            }
            Some(DialogButton::Cancel) => return false,
            _ => {}
        }
        open
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use argos_core::datetime::{DatePattern, TimePattern, date_value as day};
    use argos_core::format::FormatCode;

    fn typed(text: &str, shown: &str, value: f64, format: NumberFormat) -> Option<f64> {
        date_value(text, shown, value, format)
    }

    #[test]
    fn a_day_first_column_reads_the_typed_day_first() {
        let jan3 = day(2024, 1, 3);
        let dmy = NumberFormat::Date(DatePattern::Dmy);
        assert_eq!(typed("03/01/2024", "05/01/2024", day(2024, 1, 5).unwrap(), dmy), jan3);
        // A month-first column reads the same text as 1 March.
        let mdy = NumberFormat::Date(DatePattern::Mdy);
        assert_eq!(typed("03/01/2024", "01/05/2024", 0.0, mdy), day(2024, 3, 1));
        // A date with a time, and a custom format, are day first too.
        let jan3_13h = jan3.map(|d| d + 13.0 / 24.0);
        let codes = ["Ddd/MM/yyyy", "Dd.M.yyyy HH:mm"].map(|c| NumberFormat::Custom(FormatCode::new(c).unwrap()));
        for f in [NumberFormat::DateTime(DatePattern::Dmy, TimePattern::Hm), codes[0], codes[1]] {
            assert_eq!(typed("03/01/2024 13:00", "05/01/2024 13:00", 0.0, f), jan3_13h, "{f:?}");
        }
        let us = NumberFormat::Custom(FormatCode::new("DMM/dd/yyyy").unwrap());
        assert_eq!(typed("03/01/2024", "01/05/2024", 0.0, us), day(2024, 3, 1));
        // Text left as it was shown keeps the stored number.
        assert_eq!(typed("05/01/2024", "05/01/2024", 45_299.0, dmy), Some(45_299.0));
    }

    #[test]
    fn a_yymmdd_column_reads_its_six_digits_as_a_date() {
        let yymmdd = NumberFormat::Date(DatePattern::Yymmdd);
        assert_eq!(typed("240103", "240101", day(2024, 1, 1).unwrap(), yymmdd), day(2024, 1, 3));
        assert_eq!(typed("241340", "240101", 0.0, yymmdd), None, "month 13 is no date");
        // Two-digit years are those of cell entry: 00 to 44 are 20xx, 45 to 99 are 19xx.
        assert_eq!(typed("300102", "300101", 0.0, yymmdd), day(2030, 1, 2));
        assert_eq!(typed("440101", "300101", 0.0, yymmdd), day(2044, 1, 1));
        assert_eq!(typed("450101", "300101", 0.0, yymmdd), day(1945, 1, 1));
        let custom = NumberFormat::Custom(FormatCode::new("DyyMMdd").unwrap());
        assert_eq!(typed("240103", "240101", 0.0, custom), day(2024, 1, 3));
        // With a time.
        let with = |t| NumberFormat::DateTime(DatePattern::Yymmdd, t);
        let at = |h: f64| day(2024, 1, 3).map(|d| d + h / 24.0);
        assert_eq!(typed("240103", "240101 1300", 0.0, with(TimePattern::Hhmm)), at(0.0));
        assert_eq!(typed("240103 1330", "240101 1300", 0.0, with(TimePattern::Hhmm)), at(13.5));
        assert_eq!(typed("240103 01:30 PM", "240101 01:00 PM", 0.0, with(TimePattern::Hm12)), at(13.5));
        assert_eq!(typed("240103 2460", "240101 1300", 0.0, with(TimePattern::Hhmm)), None);
    }

    #[test]
    fn hour_columns_without_colons_read_their_digits_as_a_time() {
        let hhmm = NumberFormat::Time(TimePattern::Hhmm);
        assert_eq!(typed("1400", "1345", 0.0, hhmm), Some(14.0 / 24.0));
        assert_eq!(typed("3630", "1345", 0.0, hhmm), Some(36.5 / 24.0), "such a column counts all the hours");
        assert_eq!(hhmm.format(36.5 / 24.0), "3630");
        assert_eq!(typed("1460", "1345", 0.0, hhmm), None, "minute 60 is no time, nor day 1460");
        assert_eq!(typed("0.25", "1345", 0.0, hhmm), Some(0.25), "a number is the stored number");
        let hhmmss = NumberFormat::Time(TimePattern::Hhmmss);
        assert_eq!(typed("140030", "134510", 0.0, hhmmss), Some(50_430.0 / 86_400.0));
        assert_eq!(typed("14", "13", 0.0, NumberFormat::Time(TimePattern::H)), Some(14.0 / 24.0));
        let custom = NumberFormat::Custom(FormatCode::new("THHmm").unwrap());
        assert_eq!(typed("1400", "1345", 0.0, custom), Some(14.0 / 24.0));
    }

    #[test]
    fn an_mm_ss_column_keeps_the_hour_of_the_value() {
        let ms = NumberFormat::Time(TimePattern::Ms);
        assert_eq!(typed("05:10", "12:00", 0.5, ms), Some(0.5 + 310.0 / 86_400.0));
        // Beside a date it is the hour of the value's time of day.
        let with_date = NumberFormat::DateTime(DatePattern::Dmy, TimePattern::Ms);
        let at = |d, s: f64| day(2024, 1, d).unwrap() + s / 86_400.0;
        let got = typed("03/01/2024 05:10", "05/01/2024 12:00", at(5, 13.0 * 3600.0 + 720.0), with_date).unwrap();
        assert!((got - at(3, 13.0 * 3600.0 + 310.0)).abs() < 1e-8, "{got}");
    }

    #[test]
    fn text_that_is_no_date_gives_none() {
        assert_eq!(typed("abc", "05/01/2024", 0.0, NumberFormat::Date(DatePattern::Dmy)), None);
    }
}
