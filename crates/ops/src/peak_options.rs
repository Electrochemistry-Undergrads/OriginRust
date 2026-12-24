//! `argos analyze peaks`: the options for the Peak Analyzer's integration quantities, preset fit bounds and
//! fitted-peak properties (T800), and what they mean for `argos_core::analysis::PeakChainSpec`.

use anyhow::{Result, anyhow, bail};
use argos_core::analysis::{IntegralSpec, LimitMode, PeakBounds, PeakProperties, PeakShape};
use clap::builder::{PossibleValuesParser, TypedValueParser};
use clap::{Args, ValueEnum};

/// The 28 functions of the Peak Analyzer by name (the case does not matter with `ignore_case`).
pub fn shape_parser() -> impl TypedValueParser<Value = PeakShape> {
    PossibleValuesParser::new(PeakShape::ALL.map(PeakShape::name))
        .map(|s| PeakShape::from_name(&s).expect("one of the names"))
}

/// Quantities of the Integrate Peaks page beyond the default columns.
#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum QuantityKind {
    CurveArea,
    LeftHalfWidth,
    RightHalfWidth,
    Centroid,
}

/// Properties of the fitted peaks that need no number.
#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum PropertyKind {
    /// Area FitT: the area of the fitted function within the X of the data.
    AreaInRange,
    /// Area FitTP: the same as a percentage of all peaks.
    AreaInRangePercent,
    /// Area Intg: the trapezoid area of the fitted peak at the X of the data.
    AreaByData,
    /// Area IntgP: the same as a percentage of all peaks.
    AreaByDataPercent,
    /// Center Grvty: the centre of gravity.
    GravityCenter,
    Variance,
    Skew,
    Excess,
    /// The distance to the next peak over the mean of the two base widths (between the feet of the tangents).
    Resolution,
    Moment3,
    Moment4,
    /// Every property of this list.
    All,
}

#[derive(Args, Debug, Clone, Default)]
pub struct PeakResultArgs {
    /// Integrate every peak over this fixed window: the half width below and above its centre in X units,
    /// written LEFT:RIGHT, or one number for both.
    #[arg(long, value_name = "WIDTHS", requires = "integrate", conflicts_with = "limits")]
    pub window_width: Option<String>,
    /// Integrate from Y = 0 instead of the baseline. Heights and widths stay those above the baseline.
    #[arg(long, requires = "integrate")]
    pub from_zero: bool,
    /// Integrate only this many peaks, the first ones found (in every region).
    #[arg(long, value_name = "N", requires = "integrate", conflicts_with = "fit")]
    pub first_peaks: Option<usize>,
    /// Further integration columns, comma-separated.
    #[arg(long, value_enum, value_delimiter = ',', requires = "integrate")]
    pub quantities: Vec<QuantityKind>,
    /// Further columns with properties of the fitted peaks, comma-separated. A property that does not exist
    /// for a function (the variance of a Lorentz) stays empty.
    #[arg(long, value_enum, value_delimiter = ',', requires = "fit")]
    pub properties: Vec<PropertyKind>,
    /// Column WidthAtP: the width of each fitted peak at this percentage of its height.
    #[arg(long, value_name = "PERCENT", requires = "fit")]
    pub width_at: Option<f64>,
    /// Column AreaAbove: the area of each fitted peak above this percentage of its height.
    #[arg(long, value_name = "PERCENT", requires = "fit")]
    pub area_above: Option<f64>,
    /// Column CumArea: the area of each fitted peak from minus infinity to this distance from its centre.
    #[arg(long, value_name = "DISTANCE", requires = "fit", allow_negative_numbers = true)]
    pub area_to: Option<f64>,
    /// Also write and print the parameters of the fit with their standard errors (sheet Peak_Parameters).
    /// Functions other than gauss, lorentz and voigt always do.
    #[arg(long, requires = "fit")]
    pub parameters: bool,
    /// Keep the centre parameter (xc) of each peak within this distance of its starting value, written
    /// DOWN:UP, or one number for both. For gauss, lorentz and voigt that value is the found centre; a skewed
    /// function has its maximum (the Fit center) beside xc.
    #[arg(long, value_name = "BOUNDS", requires = "fit")]
    pub center_bounds: Option<String>,
    /// Keep each width parameter within this distance of its starting value, written as --center-bounds.
    #[arg(long, value_name = "BOUNDS", requires = "fit")]
    pub width_bounds: Option<String>,
    /// Keep each height or area parameter within this distance of its starting value, written as --center-bounds.
    #[arg(long, value_name = "BOUNDS", requires = "fit")]
    pub amplitude_bounds: Option<String>,
    /// The bounds are percentages of the starting values.
    #[arg(long, requires = "fit")]
    pub bounds_percent: bool,
}

fn two(option: &str, text: &str) -> Result<(f64, f64)> {
    let number = |t: &str| t.trim().parse::<f64>().ok().filter(|v| v.is_finite() && *v >= 0.0);
    let pair = match text.split_once(':') {
        Some((a, b)) => number(a).zip(number(b)),
        None => number(text).map(|v| (v, v)),
    };
    pair.ok_or_else(|| {
        anyhow!("--{option} takes one or two numbers of 0 or more, for example 0.5 or 0.5:1, not '{text}'")
    })
}

impl PeakResultArgs {
    pub fn limits(&self) -> Result<Option<LimitMode>> {
        let Some(text) = &self.window_width else { return Ok(None) };
        let (left, right) = two("window-width", text)?;
        Ok(Some(LimitMode::Fixed { left, right }))
    }

    pub fn integral(&self) -> IntegralSpec {
        let has = |k| self.quantities.contains(&k);
        IntegralSpec {
            from_zero: self.from_zero,
            first: self.first_peaks,
            curve_area: has(QuantityKind::CurveArea),
            left_half: has(QuantityKind::LeftHalfWidth),
            right_half: has(QuantityKind::RightHalfWidth),
            centroid: has(QuantityKind::Centroid),
        }
    }

    pub fn properties(&self) -> PeakProperties {
        let has = |k| self.properties.contains(&k) || self.properties.contains(&PropertyKind::All);
        PeakProperties {
            area_in_range: has(PropertyKind::AreaInRange),
            area_in_range_percent: has(PropertyKind::AreaInRangePercent),
            area_by_data: has(PropertyKind::AreaByData),
            area_by_data_percent: has(PropertyKind::AreaByDataPercent),
            gravity_center: has(PropertyKind::GravityCenter),
            width_at: self.width_at,
            area_above: self.area_above,
            area_to: self.area_to,
            variance: has(PropertyKind::Variance),
            skew: has(PropertyKind::Skew),
            excess: has(PropertyKind::Excess),
            resolution: has(PropertyKind::Resolution),
            moment3: has(PropertyKind::Moment3),
            moment4: has(PropertyKind::Moment4),
        }
    }

    pub fn bounds(&self) -> Result<Option<PeakBounds>> {
        let read = |option: &str, text: &Option<String>| text.as_deref().map(|t| two(option, t)).transpose();
        let b = PeakBounds {
            percent: self.bounds_percent,
            center: read("center-bounds", &self.center_bounds)?,
            width: read("width-bounds", &self.width_bounds)?,
            amplitude: read("amplitude-bounds", &self.amplitude_bounds)?,
        };
        if (b.center, b.width, b.amplitude) == (None, None, None) {
            if self.bounds_percent {
                bail!("--bounds-percent needs --center-bounds, --width-bounds or --amplitude-bounds");
            }
            return Ok(None);
        }
        Ok(Some(b))
    }
}
