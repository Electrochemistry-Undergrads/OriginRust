//! What the boxes of a box chart stand for and how they are formed (T783; graphing spec 14.36): the range of the box and
//! of its whiskers, the shape of the box, the marks at percentiles, the lines from box to box, and bars in place of
//! boxes. Every box chart of a layer has the same [`BoxForm`].

use crate::color::Color;
use crate::graph::{Dash, ErrorDirection, SymbolShape};
use argos_calc::boxstats::{Spread, Summary};
use serde::{Deserialize, Serialize};

/// The shape of a box.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum BoxStyle {
    /// Only the whiskers and the lines and symbols.
    NoBox,
    #[default]
    Box,
    /// Only the horizontal lines of the box.
    IShaped,
    Diamond,
    /// A box with a notch at the 95 % confidence interval of the median; it always runs from the first to the third
    /// quartile.
    Notched,
}

impl BoxStyle {
    pub const ALL: [BoxStyle; 5] =
        [BoxStyle::NoBox, BoxStyle::Box, BoxStyle::IShaped, BoxStyle::Diamond, BoxStyle::Notched];

    pub fn label(self) -> &'static str {
        match self {
            BoxStyle::NoBox => "No Box",
            BoxStyle::Box => "Box",
            BoxStyle::IShaped => "I-shaped Box",
            BoxStyle::Diamond => "Diamond Box",
            BoxStyle::Notched => "Notched Box",
        }
    }

    /// Whether the range of the box can be chosen.
    pub fn has_range(self) -> bool {
        !matches!(self, BoxStyle::NoBox | BoxStyle::Notched)
    }
}

/// What a box, a whisker or an error bar reaches over.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RangeKind {
    None,
    Se,
    Sd,
    Perc25To75,
    /// The box from the 10th to the 90th percentile with lines at the quartiles.
    Perc10_25_75_90,
    Perc10To90,
    Perc5To95,
    Perc1To99,
    /// The outermost values within `coef` interquartile ranges of the quartiles.
    Outlier,
    MinMax,
    /// The mean -/+ `coef`.
    Constant,
    /// From the percentile P to 100 - P.
    Custom,
    Confidence,
    GeometricSd,
    GeometricSe,
    GeometricConfidence,
}

impl RangeKind {
    /// The ranges of a box.
    pub const BOX: [RangeKind; 6] = [
        RangeKind::Se,
        RangeKind::Sd,
        RangeKind::Perc25To75,
        RangeKind::Perc10_25_75_90,
        RangeKind::Constant,
        RangeKind::Custom,
    ];
    /// The ranges of the whiskers.
    pub const WHISKER: [RangeKind; 11] = [
        RangeKind::None,
        RangeKind::Perc10To90,
        RangeKind::Perc5To95,
        RangeKind::Perc1To99,
        RangeKind::Sd,
        RangeKind::Se,
        RangeKind::Outlier,
        RangeKind::MinMax,
        RangeKind::Constant,
        RangeKind::Custom,
        RangeKind::Confidence,
    ];
    /// The ranges of the error bar of a bar.
    pub const ERROR: [RangeKind; 14] = [
        RangeKind::None,
        RangeKind::Perc10To90,
        RangeKind::Perc5To95,
        RangeKind::Perc1To99,
        RangeKind::Sd,
        RangeKind::Se,
        RangeKind::Outlier,
        RangeKind::MinMax,
        RangeKind::Constant,
        RangeKind::Custom,
        RangeKind::Confidence,
        RangeKind::GeometricSd,
        RangeKind::GeometricSe,
        RangeKind::GeometricConfidence,
    ];

    /// The ranges of the error bar of a bar that is not on the scale of the data.
    pub const DISTANCE: [RangeKind; 5] =
        [RangeKind::None, RangeKind::Sd, RangeKind::Se, RangeKind::Constant, RangeKind::Confidence];

    /// Whether the range is a distance on both sides of the mean, or of the top of a bar, and not two places among the
    /// data.
    pub fn is_distance(self) -> bool {
        matches!(self, RangeKind::Sd | RangeKind::Se | RangeKind::Constant | RangeKind::Confidence)
    }

    pub fn label(self) -> &'static str {
        match self {
            RangeKind::None => "None",
            RangeKind::Se => "SE",
            RangeKind::Sd => "SD",
            RangeKind::Perc25To75 => "Perc 25, 75",
            RangeKind::Perc10_25_75_90 => "Perc 10, 25, 75, 90",
            RangeKind::Perc10To90 => "10-90",
            RangeKind::Perc5To95 => "5-95",
            RangeKind::Perc1To99 => "1-99",
            RangeKind::Outlier => "Outlier",
            RangeKind::MinMax => "Min-Max",
            RangeKind::Constant => "Constant",
            RangeKind::Custom => "Custom Percentiles <P, 100-P>",
            RangeKind::Confidence => "Confidence Interval",
            RangeKind::GeometricSd => "Geometric SD",
            RangeKind::GeometricSe => "Geometric Mean SE",
            RangeKind::GeometricConfidence => "Geometric Mean CI",
        }
    }

    pub fn has_coef(self) -> bool {
        use RangeKind::*;
        matches!(self, Se | Sd | Outlier | Constant | GeometricSd | GeometricSe)
    }

    pub fn has_level(self) -> bool {
        matches!(self, RangeKind::Confidence | RangeKind::GeometricConfidence)
    }

    /// The factor a range starts with.
    pub fn usual_coef(self) -> f64 {
        if self == RangeKind::Outlier { BoxForm::OUTLIER_COEF } else { 1.0 }
    }
}

/// A range with its settings; the settings that a kind does not use are kept.
#[derive(Copy, Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BoxRange {
    pub kind: RangeKind,
    #[serde(default = "one")]
    pub coef: f64,
    /// P of [`RangeKind::Custom`], in percent.
    #[serde(default = "BoxRange::usual_p")]
    pub p: f64,
    /// The confidence level in percent.
    #[serde(default = "BoxRange::usual_level")]
    pub level: f64,
}

impl From<RangeKind> for BoxRange {
    fn from(kind: RangeKind) -> BoxRange {
        BoxRange { kind, coef: kind.usual_coef(), p: BoxRange::usual_p(), level: BoxRange::usual_level() }
    }
}

impl BoxRange {
    fn usual_p() -> f64 {
        25.0
    }

    fn usual_level() -> f64 {
        95.0
    }

    /// The other kind with its usual factor.
    pub fn set_kind(&mut self, kind: RangeKind) {
        if kind != self.kind {
            (self.kind, self.coef) = (kind, kind.usual_coef());
        }
    }

    /// `None` for no range and for settings that a file cannot sensibly hold.
    pub fn spread(&self) -> Option<Spread> {
        let coef = Some(self.coef).filter(|c| c.is_finite() && *c >= 0.0);
        Some(match self.kind {
            RangeKind::None => return None,
            RangeKind::Se => Spread::Se(coef?),
            RangeKind::Sd => Spread::Sd(coef?),
            RangeKind::Perc25To75 => Spread::Percentiles(25.0),
            RangeKind::Perc10_25_75_90 | RangeKind::Perc10To90 => Spread::Percentiles(10.0),
            RangeKind::Perc5To95 => Spread::Percentiles(5.0),
            RangeKind::Perc1To99 => Spread::Percentiles(1.0),
            RangeKind::Outlier => Spread::Outlier(coef?),
            RangeKind::MinMax => Spread::MinMax,
            RangeKind::Constant => Spread::Constant(coef?),
            RangeKind::Custom => Spread::Percentiles(Some(self.p).filter(|p| (0.0..=100.0).contains(p))?),
            RangeKind::Confidence => Spread::Confidence(self.level),
            RangeKind::GeometricSd => Spread::GeometricSd(coef?),
            RangeKind::GeometricSe => Spread::GeometricSe(coef?),
            RangeKind::GeometricConfidence => Spread::GeometricConfidence(self.level),
        })
    }
}

/// What the height of a bar stands for.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum BarValue {
    #[default]
    Mean,
    Count,
    Median,
    Min,
    Max,
    Sum,
    Sd,
    Se,
    GeometricMean,
}

impl BarValue {
    pub const ALL: [BarValue; 9] = [
        BarValue::Mean,
        BarValue::Count,
        BarValue::Median,
        BarValue::Min,
        BarValue::Max,
        BarValue::Sum,
        BarValue::Sd,
        BarValue::Se,
        BarValue::GeometricMean,
    ];

    pub fn label(self) -> &'static str {
        match self {
            BarValue::Mean => "Mean",
            BarValue::Count => "N",
            BarValue::Median => "Median",
            BarValue::Min => "Min",
            BarValue::Max => "Max",
            BarValue::Sum => "Sum",
            BarValue::Sd => "SD",
            BarValue::Se => "SE",
            BarValue::GeometricMean => "Geometric Mean",
        }
    }

    pub fn summary(self) -> Summary {
        match self {
            BarValue::Mean => Summary::Mean,
            BarValue::Count => Summary::Count,
            BarValue::Median => Summary::Median,
            BarValue::Min => Summary::Min,
            BarValue::Max => Summary::Max,
            BarValue::Sum => Summary::Sum,
            BarValue::Sd => Summary::Sd,
            BarValue::Se => Summary::Se,
            BarValue::GeometricMean => Summary::GeometricMean,
        }
    }

    /// Whether the height is on the scale of the data. A count, a sum or a standard deviation is not.
    pub fn is_location(self) -> bool {
        self.summary().is_location()
    }

    /// The ranges that an error bar on the bar can have.
    pub fn error_ranges(self) -> &'static [RangeKind] {
        if self.is_location() { &RangeKind::ERROR } else { &RangeKind::DISTANCE }
    }
}

/// Bars in place of the boxes.
#[derive(Copy, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BoxBar {
    pub value: BarValue,
    pub error: BoxRange,
    pub direction: ErrorDirection,
    pub outliers: bool,
}

impl Default for BoxBar {
    fn default() -> BoxBar {
        BoxBar { value: BarValue::Mean, error: RangeKind::Sd.into(), direction: ErrorDirection::Both, outliers: false }
    }
}

impl BoxBar {
    /// Another height. A count, a sum, an SD or an SE starts without an error bar: the spread of the values is not that
    /// of such a number.
    pub fn set_value(&mut self, value: BarValue) {
        if value != self.value && !value.is_location() {
            self.error = RangeKind::None.into();
        }
        self.value = value;
    }
}

/// The symbols of the values outside the whiskers.
#[derive(Copy, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct OutlierLook {
    pub show: bool,
    pub shape: SymbolShape,
    pub size_pt: f64,
    pub filled: bool,
    /// `None`: the colour of the box.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<Color>,
    /// The shape of the values more than 3 interquartile ranges from the quartiles; `None`: that of the others.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub extreme_shape: Option<SymbolShape>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub extreme_color: Option<Color>,
}

impl OutlierLook {
    /// The size of the crosses of a new box chart.
    pub const SIZE_PT: f64 = 7.0;
}

impl Default for OutlierLook {
    fn default() -> OutlierLook {
        OutlierLook {
            show: true,
            shape: SymbolShape::Cross,
            size_pt: OutlierLook::SIZE_PT,
            filled: false,
            color: None,
            extreme_shape: None,
            extreme_color: None,
        }
    }
}

/// The symbols at percentiles; `None` draws none.
#[derive(Copy, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PercentileMarks {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max: Option<SymbolShape>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub p99: Option<SymbolShape>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub median: Option<SymbolShape>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub p1: Option<SymbolShape>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min: Option<SymbolShape>,
    /// At P and 100 - P.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub custom: Option<SymbolShape>,
    pub custom_p: f64,
    pub size_pt: f64,
    pub filled: bool,
    /// `None`: the colour of the box.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<Color>,
}

impl Default for PercentileMarks {
    fn default() -> PercentileMarks {
        PercentileMarks {
            max: None,
            p99: None,
            median: None,
            p1: None,
            min: None,
            custom: None,
            custom_p: 5.0,
            size_pt: 5.0,
            filled: false,
            color: None,
        }
    }
}

impl PercentileMarks {
    /// The marks that are on: the percentile in percent and the shape.
    pub fn shown(&self) -> impl Iterator<Item = (f64, SymbolShape)> {
        let p = if self.custom_p.is_finite() { self.custom_p.clamp(0.0, 100.0) } else { 0.0 };
        [
            (100.0, self.max),
            (99.0, self.p99),
            (50.0, self.median),
            (1.0, self.p1),
            (0.0, self.min),
            (100.0 - p, self.custom),
            (p, self.custom),
        ]
        .into_iter()
        .filter_map(|(p, shape)| Some((p, shape?)))
    }
}

/// A line from box to box.
#[derive(Copy, Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ConnectLine {
    #[serde(default)]
    pub dash: Dash,
    pub width_pt: f64,
    /// `None`: the colour of the first box.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<Color>,
}

impl Default for ConnectLine {
    fn default() -> ConnectLine {
        ConnectLine { dash: Dash::Solid, width_pt: 1.0, color: None }
    }
}

/// The lines that join the boxes of a layer at the same statistic.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ConnectLines {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mean: Option<ConnectLine>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub median: Option<ConnectLine>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub percentiles: Option<ConnectLine>,
    /// The percentiles that `percentiles` joins, in percent.
    pub at: Vec<f64>,
    /// In a grouped box chart only the boxes of the same subgroup are joined.
    pub within_subgroup: bool,
}

impl Default for ConnectLines {
    fn default() -> ConnectLines {
        ConnectLines { mean: None, median: None, percentiles: None, at: vec![25.0, 75.0], within_subgroup: true }
    }
}

impl ConnectLines {
    /// The most lines at percentiles.
    pub const MOST: usize = 20;

    /// Percentiles separated by spaces, commas or semicolons, each from 0 to 100.
    pub fn parse_percentiles(text: &str) -> Result<Vec<f64>, String> {
        let words = text.split([' ', ',', ';', '\t']).filter(|w| !w.is_empty());
        let at = words
            .map(|w| {
                let v = w.trim_end_matches('%').parse::<f64>().ok().filter(|v| (0.0..=100.0).contains(v));
                v.ok_or_else(|| format!("{w}: a percentile is a number from 0 to 100"))
            })
            .collect::<Result<Vec<f64>, String>>()?;
        if at.len() > ConnectLines::MOST {
            return Err(format!("at most {} percentiles", ConnectLines::MOST));
        }
        Ok(at)
    }
}

/// The width of the boxes by their number of values.
#[derive(Copy, Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SizeWidth {
    /// Percent of the full width per value; `None`: the box with the most values has the full width.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub factor: Option<f64>,
}

/// What the boxes of a layer stand for. The default is the box chart as Origin 2016 was measured to draw it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BoxForm {
    /// Bars in place of the boxes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bar: Option<BoxBar>,
    pub style: BoxStyle,
    pub range: BoxRange,
    /// Percent of the full width, which leaves a fifth of the space between two boxes free.
    pub width_pct: f64,
    /// In place of `width_pct`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub width_by_size: Option<SizeWidth>,
    pub whisker: BoxRange,
    /// The whiskers that are drawn without a box.
    pub direction: ErrorDirection,
    /// The length of the caps in percent of the width of the box; `None`: a tenth of the space between two boxes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub caps_pct: Option<f64>,
    /// The crosses at the whisker ends that stand at data values.
    pub end_marks: bool,
    pub median_line: bool,
    pub mean_line: bool,
    pub mean_symbol: bool,
    pub outliers: OutlierLook,
    pub marks: PercentileMarks,
    pub connect: ConnectLines,
}

impl Default for BoxForm {
    fn default() -> BoxForm {
        BoxForm {
            bar: None,
            style: BoxStyle::Box,
            range: RangeKind::Perc25To75.into(),
            width_pct: 100.0,
            width_by_size: None,
            whisker: RangeKind::Outlier.into(),
            direction: ErrorDirection::Both,
            caps_pct: None,
            end_marks: true,
            median_line: true,
            mean_line: false,
            mean_symbol: true,
            outliers: OutlierLook::default(),
            marks: PercentileMarks::default(),
            connect: ConnectLines::default(),
        }
    }
}

impl BoxForm {
    /// The whiskers of a new box chart reach to the last values within this many interquartile ranges of the box.
    pub const OUTLIER_COEF: f64 = 1.5;

    pub fn is_default(&self) -> bool {
        *self == BoxForm::default()
    }

    /// The width of a box of `n` values in the full width, 0 to 1; `most` is the largest number of values of the layer.
    pub fn width_share(&self, n: usize, most: usize) -> f64 {
        let pct = match self.width_by_size {
            None => self.width_pct,
            Some(SizeWidth { factor: Some(f) }) => f * n as f64,
            Some(SizeWidth { factor: None }) => 100.0 * n as f64 / most.max(1) as f64,
        };
        if pct.is_finite() { pct.clamp(0.0, 100.0) / 100.0 } else { 1.0 }
    }
}

fn one() -> f64 {
    1.0
}

/// Gives every box chart of a layer the form `form`.
pub fn set_form(layer: &mut crate::graph::Layer, form: &BoxForm) {
    for plot in &mut layer.plots {
        if plot.kind == crate::graph::PlotKind::Box {
            plot.decor.boxes.form = form.clone();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::distribution_look::BoxLook;

    #[test]
    fn an_old_look_opens_with_the_usual_form_and_writes_none() {
        let old: BoxLook = serde_json::from_str(r#"{"show_box":false,"point_size_pt":4.0}"#).unwrap();
        assert!(old.form.is_default() && !old.show_box);
        assert!(!serde_json::to_string(&old).unwrap().contains("form"));
        assert!(BoxLook::default().is_default());
    }

    #[test]
    fn a_form_is_kept_in_a_file() {
        let form = BoxForm {
            bar: Some(BoxBar { value: BarValue::Median, error: RangeKind::GeometricSe.into(), ..Default::default() }),
            style: BoxStyle::Notched,
            whisker: BoxRange { p: 12.5, ..RangeKind::Custom.into() },
            width_by_size: Some(SizeWidth { factor: Some(0.25) }),
            marks: PercentileMarks { max: Some(SymbolShape::HBar), ..Default::default() },
            connect: ConnectLines { mean: Some(ConnectLine::default()), ..Default::default() },
            ..Default::default()
        };
        let text = serde_json::to_string(&BoxLook { form: form.clone(), ..Default::default() }).unwrap();
        assert_eq!(serde_json::from_str::<BoxLook>(&text).unwrap().form, form);
        // a range needs only its kind
        let r: BoxRange = serde_json::from_str(r#"{"kind":"Sd"}"#).unwrap();
        assert_eq!(r, RangeKind::Sd.into());
    }

    #[test]
    fn settings_out_of_range_give_no_range() {
        assert_eq!(BoxRange { coef: f64::NAN, ..RangeKind::Sd.into() }.spread(), None);
        assert_eq!(BoxRange { coef: -1.0, ..RangeKind::Outlier.into() }.spread(), None);
        assert_eq!(BoxRange { p: 101.0, ..RangeKind::Custom.into() }.spread(), None);
        assert_eq!(BoxRange::from(RangeKind::None).spread(), None);
        let mut r = BoxRange::from(RangeKind::Outlier);
        r.set_kind(RangeKind::Sd);
        assert_eq!(r.spread(), Some(Spread::Sd(1.0)), "the 1.5 of the outliers is not kept");
    }

    #[test]
    fn widths_by_the_number_of_values() {
        let mut f = BoxForm::default();
        assert_eq!(f.width_share(3, 12), 1.0);
        f.width_by_size = Some(SizeWidth::default());
        assert_eq!((f.width_share(3, 12), f.width_share(12, 12)), (0.25, 1.0));
        f.width_by_size = Some(SizeWidth { factor: Some(5.0) });
        assert_eq!((f.width_share(3, 12), f.width_share(40, 40)), (0.15, 1.0));
    }

    #[test]
    fn percentiles_are_read_from_a_list() {
        assert_eq!(ConnectLines::parse_percentiles(" 25 75, 90% "), Ok(vec![25.0, 75.0, 90.0]));
        assert!(ConnectLines::parse_percentiles("25 x").unwrap_err().starts_with("x: "));
        assert!(ConnectLines::parse_percentiles("120").is_err() && ConnectLines::parse_percentiles("nan").is_err());
    }
}
