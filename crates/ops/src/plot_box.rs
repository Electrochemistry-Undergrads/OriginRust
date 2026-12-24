//! The options of box charts (T783; graphing spec 14.36) of `argos plot`, `argos export` and the MCP plot tool.

use crate::plot::{PlotSpec, Style};
use anyhow::{Result, anyhow, bail};
use argos_core::box_form::*;
use argos_core::graph::{ErrorDirection, PlotKind, SymbolShape};
use argos_core::template::Template;
use argos_core::{Project, WindowId};

fn has_settings(s: &Style) -> bool {
    [
        &s.box_style,
        &s.box_range,
        &s.whisker_range,
        &s.box_width,
        &s.box_bar,
        &s.box_error,
        &s.box_percentiles,
        &s.box_outliers,
        &s.box_connect,
    ]
    .iter()
    .any(|o| o.is_some())
}

fn number(option: &str, text: &str, range: std::ops::RangeInclusive<f64>) -> Result<f64> {
    let v = text.trim().trim_end_matches('%').parse::<f64>().ok().filter(|v| range.contains(v));
    v.ok_or_else(|| anyhow!("{option}: needs a number from {} to {}, not {text}", range.start(), range.end()))
}

/// A range such as `sd`, `se:2`, `10-90`, `outlier:3`, `constant:0.5`, `perc:20` or `ci:99`; `all` are the kinds that
/// the option takes.
fn range(option: &str, text: &str, all: &[RangeKind]) -> Result<BoxRange> {
    let lower = text.trim().to_ascii_lowercase();
    let (name, value) = lower.split_once(':').map_or((lower.as_str(), None), |(n, v)| (n.trim(), Some(v)));
    let kind = match name {
        "none" => RangeKind::None,
        "se" => RangeKind::Se,
        "sd" => RangeKind::Sd,
        "25-75" => RangeKind::Perc25To75,
        "10-25-75-90" => RangeKind::Perc10_25_75_90,
        "10-90" => RangeKind::Perc10To90,
        "5-95" => RangeKind::Perc5To95,
        "1-99" => RangeKind::Perc1To99,
        "outlier" => RangeKind::Outlier,
        "min-max" => RangeKind::MinMax,
        "constant" => RangeKind::Constant,
        "perc" => RangeKind::Custom,
        "ci" => RangeKind::Confidence,
        "geosd" => RangeKind::GeometricSd,
        "geose" => RangeKind::GeometricSe,
        "geoci" => RangeKind::GeometricConfidence,
        _ => RangeKind::None,
    };
    if !all.contains(&kind) || (kind == RangeKind::None && name != "none") {
        let words = all.iter().map(|k| word(*k)).collect::<Vec<_>>().join(", ");
        bail!("{option} {text}: choose one of {words}");
    }
    let mut r = BoxRange::from(kind);
    match value {
        None if matches!(kind, RangeKind::Constant | RangeKind::Custom) => {
            bail!("{option} {name}: give its number, as {}", word(kind))
        }
        None => {}
        Some(v) if kind.has_coef() => r.coef = number(option, v, 0.0..=1e9)?,
        Some(v) if kind.has_level() => r.level = number(option, v, 0.1..=99.99)?,
        Some(v) if kind == RangeKind::Custom => r.p = number(option, v, 0.0..=100.0)?,
        Some(_) => bail!("{option} {text}: {name} takes no number"),
    }
    Ok(r)
}

fn word(kind: RangeKind) -> &'static str {
    match kind {
        RangeKind::None => "none",
        RangeKind::Se => "se[:FACTOR]",
        RangeKind::Sd => "sd[:FACTOR]",
        RangeKind::Perc25To75 => "25-75",
        RangeKind::Perc10_25_75_90 => "10-25-75-90",
        RangeKind::Perc10To90 => "10-90",
        RangeKind::Perc5To95 => "5-95",
        RangeKind::Perc1To99 => "1-99",
        RangeKind::Outlier => "outlier[:FACTOR]",
        RangeKind::MinMax => "min-max",
        RangeKind::Constant => "constant:VALUE",
        RangeKind::Custom => "perc:P",
        RangeKind::Confidence => "ci[:LEVEL]",
        RangeKind::GeometricSd => "geosd[:FACTOR]",
        RangeKind::GeometricSe => "geose[:FACTOR]",
        RangeKind::GeometricConfidence => "geoci[:LEVEL]",
    }
}

/// `base` with the settings the request names.
fn form_with(s: &Style, base: BoxForm) -> Result<BoxForm> {
    let mut form = base;
    if let Some(style) = s.box_style.as_deref().map(str::trim) {
        form.style = match style.to_ascii_lowercase().as_str() {
            "none" => BoxStyle::NoBox,
            "box" => BoxStyle::Box,
            "i" => BoxStyle::IShaped,
            "diamond" => BoxStyle::Diamond,
            "notched" => BoxStyle::Notched,
            _ => bail!("--box-style {style}: choose none, box, i, diamond or notched"),
        };
    }
    if let Some(r) = &s.box_range {
        form.range = range("--box-range", r, &RangeKind::BOX)?;
        if !form.style.has_range() {
            bail!("--box-range: a notched box stands on the quartiles, and without a box there is no range");
        }
    }
    if let Some(r) = &s.whisker_range {
        form.whisker = range("--whisker-range", r, &RangeKind::WHISKER)?;
    }
    if let Some(w) = s.box_width.as_deref().map(str::trim) {
        let lower = w.to_ascii_lowercase();
        form.width_by_size = match lower.strip_prefix("size") {
            Some("") => Some(SizeWidth { factor: None }),
            Some(f) if f.starts_with(':') => {
                Some(SizeWidth { factor: Some(number("--box-width", &f[1..], 0.0..=100.0)?) })
            }
            _ => {
                form.width_pct = number("--box-width", w, 0.0..=100.0)?;
                None
            }
        };
    }
    if let Some(v) = s.box_bar.as_deref().map(str::trim) {
        let value = match v.to_ascii_lowercase().as_str() {
            "none" => None,
            "mean" => Some(BarValue::Mean),
            "n" => Some(BarValue::Count),
            "median" => Some(BarValue::Median),
            "min" => Some(BarValue::Min),
            "max" => Some(BarValue::Max),
            "sum" => Some(BarValue::Sum),
            "sd" => Some(BarValue::Sd),
            "se" => Some(BarValue::Se),
            "geomean" => Some(BarValue::GeometricMean),
            _ => bail!("--box-bar {v}: choose none, mean, n, median, min, max, sum, sd, se or geomean"),
        };
        form.bar = value.map(|value| {
            let mut bar = form.bar.unwrap_or_default();
            bar.set_value(value);
            bar
        });
    }
    if let Some(e) = &s.box_error {
        let Some(bar) = &mut form.bar else { bail!("--box-error needs --box-bar, bars in place of the boxes") };
        // +SD and -SD are the upper and the lower half alone.
        let (direction, text) = match e.trim().split_at_checked(1) {
            Some(("+", rest)) => (ErrorDirection::Plus, rest),
            Some(("-", rest)) => (ErrorDirection::Minus, rest),
            _ => (ErrorDirection::Both, e.trim()),
        };
        let error = range("--box-error", text, &RangeKind::ERROR)?;
        if !bar.value.error_ranges().contains(&error.kind) {
            bail!(
                "--box-error {e}: a bar of N, a sum, an SD or an SE is not on the scale of the data; choose sd, se, constant, ci or none"
            );
        }
        (bar.direction, bar.error) = (direction, error);
    }
    if let Some(list) = &s.box_percentiles {
        percentiles(&mut form.marks, list)?;
    }
    if let Some(o) = s.box_outliers.as_deref().map(str::trim) {
        (form.outliers.show, form.outliers.extreme_shape) = match o.to_ascii_lowercase().as_str() {
            "none" => (false, None),
            "all" => (true, None),
            "extreme" => (true, Some(SymbolShape::Star)),
            _ => bail!("--box-outliers {o}: choose none, all or extreme (extreme values with a star)"),
        };
        if let Some(bar) = &mut form.bar {
            bar.outliers = form.outliers.show;
        }
    }
    if let Some(list) = &s.box_connect {
        connect(&mut form.connect, list)?;
    }
    Ok(form)
}

/// `max`, `99`, `median`, `1`, `min` and one other percentile P, which marks P and 100 - P; or `none`.
fn percentiles(marks: &mut PercentileMarks, list: &str) -> Result<()> {
    *marks = PercentileMarks { size_pt: marks.size_pt, filled: marks.filled, color: marks.color, ..Default::default() };
    for w in list.split(',').map(|w| w.trim().to_ascii_lowercase()).filter(|w| !w.is_empty() && w != "none") {
        match w.trim_end_matches('%') {
            "max" => marks.max = Some(SymbolShape::HBar),
            "min" => marks.min = Some(SymbolShape::HBar),
            "99" => marks.p99 = Some(SymbolShape::Cross),
            "1" => marks.p1 = Some(SymbolShape::Cross),
            "median" | "50" => marks.median = Some(SymbolShape::Circle),
            p if marks.custom.is_none() => {
                marks.custom_p = number("--box-percentiles", p, 0.0..=100.0)?;
                marks.custom = Some(SymbolShape::FivePointStar);
            }
            p => bail!("--box-percentiles: {p} is a second percentile besides max, 99, median, 1 and min"),
        }
    }
    Ok(())
}

/// `mean`, `median` and percentiles; or `none`.
fn connect(lines: &mut ConnectLines, list: &str) -> Result<()> {
    let line = |old: Option<ConnectLine>| Some(old.unwrap_or_default());
    let old = std::mem::replace(lines, ConnectLines { within_subgroup: lines.within_subgroup, ..Default::default() });
    let mut at = Vec::new();
    for w in list.split(',').map(|w| w.trim().to_ascii_lowercase()).filter(|w| !w.is_empty() && w != "none") {
        match w.as_str() {
            "mean" => lines.mean = line(old.mean),
            "median" => lines.median = line(old.median),
            p => at.extend(ConnectLines::parse_percentiles(p).map_err(|e| anyhow!("--box-connect: {e}"))?),
        }
    }
    if at.len() > ConnectLines::MOST {
        bail!("--box-connect: at most {} percentiles", ConnectLines::MOST);
    }
    if !at.is_empty() {
        (lines.percentiles, lines.at) = (line(old.percentiles), at);
    }
    Ok(())
}

/// Refuses the options where no box chart is made, before anything is made.
pub(crate) fn validate(a: &PlotSpec) -> Result<()> {
    if !has_settings(&a.style) || a.graph.is_some() {
        return Ok(());
    }
    let template = a.template.as_deref().and_then(Template::from_name);
    // A name that is no template can be a template of the user, which may hold box charts.
    if !matches!(template, Some(Template::BoxChart | Template::GroupedBox))
        && (template.is_some() || a.template.is_none())
    {
        bail!("the box chart options need -t box or -t grouped-box, or --graph with a box chart");
    }
    if template.is_some() {
        form_with(&a.style, BoxForm::default())?;
    }
    Ok(())
}

/// Changes the box charts of a graph. Nothing is changed where an option cannot be used.
pub(crate) fn restyle(project: &mut Project, graph: WindowId, s: &Style) -> Result<()> {
    if !has_settings(s) {
        return Ok(());
    }
    let Some(g) = project.graph(graph) else { return Ok(()) };
    let mut forms = Vec::new();
    for (l, layer) in g.layers.iter().enumerate() {
        if let Some(first) = layer.plots.iter().find(|p| p.kind == PlotKind::Box) {
            forms.push((l, form_with(s, first.decor.boxes.form.clone())?));
        }
    }
    if forms.is_empty() {
        bail!("the box chart options need a graph with a box chart");
    }
    let g = project.graph_mut(graph).expect("it is there");
    forms.iter().for_each(|(l, form)| set_form(&mut g.layers[*l], form));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn form(change: impl Fn(&mut Style)) -> Result<BoxForm> {
        let mut s = Style::default();
        change(&mut s);
        form_with(&s, BoxForm::default())
    }

    fn whisker(text: &str) -> Result<BoxRange> {
        form(|s| s.whisker_range = Some(text.into())).map(|f| f.whisker)
    }

    #[test]
    fn ranges_are_read_with_their_number() {
        assert_eq!(whisker("sd").unwrap(), RangeKind::Sd.into());
        assert_eq!(whisker("SE:2.5").unwrap(), BoxRange { coef: 2.5, ..RangeKind::Se.into() });
        assert_eq!(whisker("outlier").unwrap().coef, 1.5);
        assert_eq!(whisker("ci:99").unwrap().level, 99.0);
        assert_eq!(whisker("perc:20").unwrap().p, 20.0);
        for (text, part) in [
            ("sigma", "choose one of none"),
            ("25-75", "choose one of"),
            ("geosd", "choose one of"),
            ("min-max:3", "takes no number"),
            ("constant", "constant:VALUE"),
            ("sd:x", "needs a number"),
            ("sd:nan", "needs a number"),
            ("perc:120", "from 0 to 100"),
        ] {
            let e = whisker(text).unwrap_err().to_string();
            assert!(e.contains(part), "{text}: {e}");
        }
    }

    #[test]
    fn widths_bars_marks_and_lines() {
        assert_eq!(form(|s| s.box_width = Some("40".into())).unwrap().width_pct, 40.0);
        let size = |t: &str| form(|s| s.box_width = Some(t.into())).unwrap().width_by_size;
        assert_eq!(size("size"), Some(SizeWidth { factor: None }));
        assert_eq!(size("size:2.5"), Some(SizeWidth { factor: Some(2.5) }));
        assert!(form(|s| s.box_width = Some("sizes".into())).is_err());

        let bar = form(|s| (s.box_bar, s.box_error) = (Some("geomean".into()), Some("+geoci:90".into()))).unwrap().bar;
        let bar = bar.unwrap();
        assert_eq!((bar.value, bar.direction), (BarValue::GeometricMean, ErrorDirection::Plus));
        assert_eq!((bar.error.kind, bar.error.level), (RangeKind::GeometricConfidence, 90.0));
        assert!(form(|s| s.box_error = Some("sd".into())).unwrap_err().to_string().contains("--box-bar"));
        // a count starts without an error bar and can have one that is a distance
        let n = |e: Option<&str>| form(|s| (s.box_bar, s.box_error) = (Some("n".into()), e.map(Into::into)));
        assert_eq!(n(None).unwrap().bar.unwrap().error.kind, RangeKind::None);
        assert_eq!(n(Some("sd")).unwrap().bar.unwrap().error.kind, RangeKind::Sd);
        assert!(n(Some("10-90")).unwrap_err().to_string().contains("not on the scale of the data"));

        let marks = form(|s| s.box_percentiles = Some("max,1%,5".into())).unwrap().marks;
        assert!(marks.max.is_some() && marks.p1.is_some() && marks.min.is_none() && marks.median.is_none());
        assert!(marks.custom.is_some() && marks.custom_p == 5.0);
        assert!(form(|s| s.box_percentiles = Some("5,10".into())).is_err());

        let lines = form(|s| s.box_connect = Some("mean,25,75".into())).unwrap().connect;
        assert!(lines.mean.is_some() && lines.median.is_none() && lines.percentiles.is_some());
        assert_eq!(lines.at, [25.0, 75.0]);
        assert!(form(|s| s.box_connect = Some("mode".into())).is_err());
        let notched = form(|s| (s.box_style, s.box_range) = (Some("notched".into()), Some("sd".into())));
        assert!(notched.is_err());
    }
}
