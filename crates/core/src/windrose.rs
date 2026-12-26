//! Plot > Specialized > Wind Rose - Binned Data and Wind Rose - Raw Data (T113; Raw Data measured against
//! Origin 2016's `plot_windrose` by T324, `docs/spec/graphing.md`, "Wind rose").
//!
//! - A wind rose is a polar layer with north (0 degrees) up and the angles running clockwise. Each
//!   direction sector holds a pile of wedges, one per speed band, from the centre outwards.
//! - **Binned Data** plots an existing frequency table: the X column holds the sector directions (degrees,
//!   or text such as N, NNE, ... spread evenly round the circle), and each selected Y column is one speed
//!   band, piled in selection order.
//! - **Raw Data** bins the rows itself: the X column holds the directions in degrees and the selected Y
//!   column the speeds. As Origin's (measured): 16 sectors centred on 0, 22.5, ... degrees; equal speed bands
//!   from 0 whose width is the 1-2-5 step nearest a fifth of the top speed, up to the first multiple above it,
//!   then an open band ">= that"; a band's wedge is the count of the rows in the sector and the band.
//! - One plot per band, so the legend lists the bands. Bands are coloured black, yellow, red, blue, green,
//!   cyan (Origin's), outlined in black.
//! - The options of `plot_windrose` ([`WindRoseOptions`], T807) set the sectors, the speed bins, percent,
//!   Blowing To, the calm circle and paddles; the binned numbers also go to a `WindRose` sheet of the source
//!   book ([`WindRoseTable`]). Calms are the records with speed 0 (Origin's help); they are in no band.

use crate::Color;
use crate::analysis::free_sheet_name;
use crate::column::{Column, ColumnData, Designation};
use crate::graph::{Coords, PlotKind};
use crate::ids::{ColumnId, WindowId};
use crate::project::{Project, ProjectError};
use crate::template::Template;
use crate::worksheet::Worksheet;
use serde::{Deserialize, Serialize};

/// One speed band of a wind rose plot (in [`crate::graph::PlotDecor::wind_rose`]). The fields after `speed`
/// came with T807; their defaults draw a graph saved earlier as it was.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct WindRoseSpec {
    /// Raw Data: the number of direction sectors.
    pub sectors: usize,
    /// Raw Data: the band's speed range `[lo, hi)` (`hi` included for the top band); `None` for Binned
    /// Data, whose Y column holds the band's frequencies.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speed: Option<(f64, f64, bool)>,
    /// Compass names round the circle: 4, 8 or 16 of them (0: degrees).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub labels: u8,
    /// Raw Data: speeds of 0 are calms, counted apart from the bands.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub calms: bool,
    /// Raw Data: the wedges are percent of all records, not counts.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub percent: bool,
    /// Raw Data: the directions are where the wind blows to (the data plus 180 degrees).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub blowing_to: bool,
    /// Bars of one width (Origin's Paddle spoke style) instead of sectors.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub paddle: bool,
}

fn is_zero(v: &u8) -> bool {
    *v == 0
}

/// The number of sectors of Raw Data unless chosen otherwise.
pub const RAW_SECTORS: usize = 16;
/// The most sectors and the most speed bands a wind rose takes.
pub const MAX_SECTORS: usize = 360;
pub const MAX_BANDS: usize = 100;
/// The radius of the calm circle as a part of the whole circle (Origin's help: 15 % of the radial scale).
pub const CALM_CIRCLE: f64 = 0.15;

/// How the speed bins are given (Origin's Bins).
#[derive(Clone, Debug, PartialEq)]
pub enum WindBins {
    /// Bands of one width, automatic unless given.
    Increment(Option<f64>),
    /// The upper end of each band, from the minimum speed up.
    Ends(Vec<f64>),
}

/// The options of Wind Rose - Raw Data (Origin's `plot_windrose`). The default is the graph measured in
/// Origin 2016: 16 sectors, 16 compass names, automatic speed bands, counts.
#[derive(Clone, Debug, PartialEq)]
pub struct WindRoseOptions {
    pub sectors: usize,
    /// 4, 8 or 16 compass names round the circle.
    pub labels: u8,
    pub paddle: bool,
    /// Minimum Speed; automatic: 0.
    pub minimum: Option<f64>,
    /// Maximum Speed, where the open band starts; automatic: the first band edge above the top speed.
    pub maximum: Option<f64>,
    pub bins: WindBins,
    pub calm_circle: bool,
    pub blowing_to: bool,
    pub percent: bool,
    /// Also list each speed band's total in the sheet.
    pub subtotal: bool,
}

impl Default for WindRoseOptions {
    fn default() -> Self {
        WindRoseOptions {
            sectors: RAW_SECTORS,
            labels: 16,
            paddle: false,
            minimum: None,
            maximum: None,
            bins: WindBins::Increment(None),
            calm_circle: false,
            blowing_to: false,
            percent: false,
            subtotal: false,
        }
    }
}

impl WindRoseOptions {
    /// Why the options cannot be used, if they cannot.
    pub fn check(&self) -> Result<(), String> {
        if !(2..=MAX_SECTORS).contains(&self.sectors) {
            return Err(format!("the number of direction sectors must be from 2 to {MAX_SECTORS}"));
        }
        if ![4, 8, 16].contains(&self.labels) {
            return Err("there are 4, 8 or 16 direction labels".into());
        }
        let lo = self.minimum.unwrap_or(0.0);
        if !(lo >= 0.0 && lo.is_finite()) {
            return Err("the minimum speed must be 0 or above".into());
        }
        if let Some(hi) = self.maximum
            && !(hi > lo && hi.is_finite())
        {
            return Err("the maximum speed must be above the minimum speed".into());
        }
        match &self.bins {
            WindBins::Increment(Some(step)) if !(*step > 0.0 && step.is_finite()) => {
                Err("the speed increment must be above 0".into())
            }
            WindBins::Increment(_) => Ok(()),
            WindBins::Ends(ends) => {
                if self.maximum.is_some() {
                    Err("with bin ends the last end is the maximum speed: leave the maximum automatic".into())
                } else if ends.is_empty() || ends.len() >= MAX_BANDS {
                    Err(format!("give 1 to {} bin ends", MAX_BANDS - 1))
                } else if ends.iter().any(|e| !e.is_finite()) {
                    Err("the bin ends must be numbers".into())
                } else if !std::iter::once(&lo).chain(ends).is_sorted_by(|a, b| a < b) {
                    Err("the bin ends must rise and be above the minimum speed".into())
                } else {
                    Ok(())
                }
            }
        }
    }

    /// The speed bands for a top speed, the last one open ([`OPEN_TOP`]).
    pub fn bands(&self, top: f64) -> Result<Vec<(f64, f64)>, String> {
        self.check()?;
        let lo = self.minimum.unwrap_or(0.0);
        let mut edges = vec![lo];
        match &self.bins {
            WindBins::Ends(ends) => edges.extend(ends),
            WindBins::Increment(step) => {
                let top = if top.is_finite() { top } else { 0.0 };
                let step = step.unwrap_or_else(|| band_step(self.maximum.unwrap_or(top) - lo));
                // The number of closed bands.
                let count = match self.maximum {
                    Some(hi) => ((hi - lo) / step - 1e-9).ceil(),
                    None => (((top - lo) / step) + 1e-9).floor() + 1.0,
                }
                .max(1.0);
                if count >= MAX_BANDS as f64 {
                    return Err(format!("more than {MAX_BANDS} speed bands: give a larger increment"));
                }
                edges.extend((1..=count as usize).map(|k| tidy(lo + k as f64 * step)));
                if let (Some(hi), Some(last)) = (self.maximum, edges.last_mut()) {
                    *last = hi;
                }
            }
        }
        // The labels round to 12 digits: edges that agree there make bands nobody can tell apart.
        if !edges.windows(2).all(|w| tidy(w[0]) < tidy(w[1])) {
            return Err(match self.bins {
                WindBins::Increment(_) => "the increment is too small for these speeds".into(),
                WindBins::Ends(_) => "the bin ends are too close to tell apart".into(),
            });
        }
        let mut bands: Vec<(f64, f64)> = edges.windows(2).map(|w| (w[0], w[1])).collect();
        bands.push((edges[edges.len() - 1], OPEN_TOP));
        Ok(bands)
    }
}

/// Rounds a computed band edge to 12 digits, so that 7.5 + 4 x 0.6 is the 9.9 of the data.
fn tidy(v: f64) -> f64 {
    format!("{v:.11e}").parse().unwrap_or(v)
}

/// The compass names, clockwise from north: 4, 8 or 16.
pub fn compass_names(n: u8) -> Vec<String> {
    const ALL: [&str; 16] =
        ["N", "NNE", "NE", "ENE", "E", "ESE", "SE", "SSE", "S", "SSW", "SW", "WSW", "W", "WNW", "NW", "NNW"];
    let step = 16 / usize::from(n.clamp(1, 16));
    ALL.iter().step_by(step.max(1)).map(|s| (*s).to_string()).collect()
}

/// The records of a wind rose as `(sector, speed)`: the rows with a direction and a speed of 0 or more.
pub fn records(
    directions: &[f64],
    speeds: &[f64],
    sectors: usize,
    blowing_to: bool,
) -> impl Iterator<Item = (usize, f64)> {
    let turn = if blowing_to { 180.0 } else { 0.0 };
    directions
        .iter()
        .zip(speeds)
        .filter(|(_, s)| s.is_finite() && **s >= 0.0)
        .filter_map(move |(&d, &s)| Some((sector_of(d + turn, sectors)?, s)))
}

/// One speed band's values by sector, and the calms by sector.
#[derive(Clone, Debug, PartialEq)]
pub struct WindBand {
    pub values: Vec<f64>,
    pub calms: Vec<f64>,
    /// The number of records, calms included (0 for none).
    pub total: usize,
}

/// Bins the records of one band `[lo, hi)`, as counts or (`percent`) as percent of all records.
pub fn bin_band(directions: &[f64], speeds: &[f64], spec: &WindRoseSpec) -> WindBand {
    let n = spec.sectors.max(1);
    let (lo, hi, closed) = spec.speed.unwrap_or((0.0, OPEN_TOP, false));
    let mut band = WindBand { values: vec![0.0; n], calms: vec![0.0; n], total: 0 };
    for (k, s) in records(directions, speeds, n, spec.blowing_to) {
        band.total += 1;
        if spec.calms && s == 0.0 {
            band.calms[k] += 1.0;
        } else if s >= lo && (s < hi || (closed && s <= hi)) {
            band.values[k] += 1.0;
        }
    }
    if spec.percent && band.total > 0 {
        let scale = 100.0 / band.total as f64;
        band.values.iter_mut().chain(&mut band.calms).for_each(|v| *v *= scale);
    }
    band
}

/// The binned numbers of a wind rose: what Origin writes into its `WindRose` sheet.
#[derive(Clone, Debug, PartialEq)]
pub struct WindRoseTable {
    /// The centre of each sector in degrees.
    pub centres: Vec<f64>,
    pub bands: Vec<(f64, f64)>,
    /// `values[band][sector]`, counts or percent.
    pub values: Vec<Vec<f64>>,
    /// The calms of each sector.
    pub calms: Vec<f64>,
    /// The records, calms included.
    pub total: usize,
    /// Records above speed 0 but below the minimum speed: in no band and no calm.
    pub below: usize,
}

/// The text of a band: "0 - 2", ">= 10".
pub fn band_label((lo, hi): (f64, f64)) -> String {
    if hi == OPEN_TOP { format!(">= {}", edge(lo)) } else { format!("{} - {}", edge(lo), edge(hi)) }
}

/// Bins directions and speeds by the options.
pub fn table(directions: &[f64], speeds: &[f64], options: &WindRoseOptions) -> Result<WindRoseTable, String> {
    let top = speeds.iter().copied().filter(|v| v.is_finite()).fold(0.0, f64::max);
    let bands = options.bands(top)?;
    let spec = WindRoseSpec {
        sectors: options.sectors,
        calms: true,
        percent: options.percent,
        blowing_to: options.blowing_to,
        ..WindRoseSpec::default()
    };
    let mut out = WindRoseTable {
        centres: (0..options.sectors).map(|k| k as f64 * 360.0 / options.sectors as f64).collect(),
        values: Vec::new(),
        calms: Vec::new(),
        total: 0,
        below: records(directions, speeds, options.sectors, false).filter(|&(_, s)| s > 0.0 && s < bands[0].0).count(),
        bands,
    };
    for &(lo, hi) in &out.bands {
        let band = bin_band(directions, speeds, &WindRoseSpec { speed: Some((lo, hi, false)), ..spec });
        out.values.push(band.values);
        (out.calms, out.total) = (band.calms, band.total);
    }
    if out.total == 0 {
        return Err("no row has a direction in degrees and a speed of 0 or more".into());
    }
    Ok(out)
}

/// The colours of the speed bands, from the slowest (Origin 2016's, measured).
pub const BAND_COLORS: [Color; 6] = [
    Color::rgb(0, 0, 0),
    Color::rgb(255, 255, 0),
    Color::rgb(255, 0, 0),
    Color::rgb(0, 0, 255),
    Color::rgb(0, 128, 0),
    Color::rgb(0, 255, 255),
];

/// The upper speed of the open top band (a finite number, so that it saves as JSON).
pub const OPEN_TOP: f64 = f64::MAX;

/// Origin's speed step (measured): the 1, 2 or 5 times a power of ten nearest a fifth of the top speed
/// (8.5 gives 2, 25.5 gives 5, 0.85 gives 0.2).
pub fn band_step(top: f64) -> f64 {
    if !(top > 0.0 && top.is_finite()) {
        return 1.0;
    }
    let raw = top / 5.0;
    let decade = 10f64.powf(raw.log10().floor());
    [1.0, 2.0, 5.0, 10.0]
        .iter()
        .map(|m| m * decade)
        .min_by(|a, b| (a / raw).ln().abs().total_cmp(&(b / raw).ln().abs()))
        .unwrap_or(decade)
}

/// Origin's speed bands for a top speed (measured): `[k s, (k + 1) s)` up to the first multiple of the
/// step above the top speed, then the open band from there.
pub fn raw_bands(top: f64) -> Vec<(f64, f64)> {
    WindRoseOptions::default().bands(top).expect("the automatic bands are few")
}

/// Writes a band edge without trailing zeros.
fn edge(v: f64) -> String {
    format!("{}", tidy(v))
}

/// The sector a direction in degrees falls in, of `n` sectors centred on 0, 360/n, ...
pub fn sector_of(direction: f64, n: usize) -> Option<usize> {
    if !direction.is_finite() || n == 0 {
        return None;
    }
    let w = 360.0 / n as f64;
    // A direction on a boundary goes to the next sector (measured), also where the width is not exact.
    Some(((direction.rem_euclid(360.0) / w + 0.5 + 1e-9).floor() as usize) % n)
}

impl Project {
    /// The direction column (the X of the speed column) and the values of both. Masked cells and the rows
    /// that plotting ignores (the worksheet filter) are missing, and so are the speeds outside the speed
    /// column's data range (Set As Begin / Set As End), as for the graph.
    pub fn wind_rose_columns(&self, speed: ColumnId) -> Result<(ColumnId, Vec<f64>, Vec<f64>), ProjectError> {
        let (_, sheet, _) = self.locate(speed).ok_or(ProjectError::NoSuchColumn(speed))?;
        let x = sheet.column_index(speed).and_then(|i| sheet.x_for(i));
        let Some(x) = x else {
            return Err(ProjectError::WindRoseColumns("a wind rose needs an X column of directions"));
        };
        let numbers = |c: &Column| sheet.values_of(c).map(std::borrow::Cow::into_owned).unwrap_or_default();
        let mut speeds = self.column(speed).map(numbers).unwrap_or_default();
        if let Some(range) = self.column(speed).and_then(|c| c.data_range) {
            for (_, v) in speeds.iter_mut().enumerate().filter(|(r, _)| !range.contains(*r)) {
                *v = f64::NAN;
            }
        }
        Ok((x.id, numbers(x), speeds))
    }

    /// Plots a wind rose from the selected Y columns `ys` and the X column of the first: Raw Data takes
    /// one speed column, Binned Data one frequency column per speed band.
    pub fn plot_wind_rose(&mut self, template: Template, ys: &[ColumnId]) -> Result<WindowId, ProjectError> {
        if template == Template::WindRoseRaw {
            return self.plot_wind_rose_raw(ys, &WindRoseOptions::default());
        }
        let first = *ys
            .first()
            .ok_or(ProjectError::WindRoseColumns("a wind rose needs a Y column with an X column of directions"))?;
        let (book, sheet, _) = self.locate(first).ok_or(ProjectError::NoSuchColumn(first))?;
        let x = sheet.column_index(first).and_then(|i| sheet.x_for(i));
        let Some(x) = x else {
            return Err(ProjectError::WindRoseColumns("a wind rose needs an X column of directions"));
        };
        // More than 8 directions take 16 names (Argos's choice).
        let labels = if x.data.len() > 8 { 16 } else { 8 };
        let (x, name) = (x.id, book.title_for_graph());
        let bands = ys.iter().map(|&y| (y, WindRoseSpec { labels, ..WindRoseSpec::default() }, None)).collect();
        self.wind_rose_graph(template, x, name, bands)
    }

    /// Wind Rose - Raw Data with options, from one speed column with its X column of directions: the graph,
    /// and the binned numbers on a new `WindRose` sheet of the source book.
    pub fn plot_wind_rose_raw(&mut self, ys: &[ColumnId], options: &WindRoseOptions) -> Result<WindowId, ProjectError> {
        let &[speed] = ys else {
            return Err(ProjectError::WindRoseColumns(
                "Wind Rose - Raw Data takes one speed column with its X column of directions",
            ));
        };
        let (x, directions, speeds) = self.wind_rose_columns(speed)?;
        let table = table(&directions, &speeds, options).map_err(ProjectError::WindRose)?;
        let (book, _, _) = self.locate(speed).ok_or(ProjectError::NoSuchColumn(speed))?;
        let (book_id, name) = (book.id, book.title_for_graph());
        let bands = table
            .bands
            .iter()
            .map(|&(lo, hi)| {
                let spec = WindRoseSpec {
                    sectors: options.sectors,
                    speed: Some((lo, hi, false)),
                    labels: options.labels,
                    calms: true,
                    percent: options.percent,
                    blowing_to: options.blowing_to,
                    paddle: options.paddle,
                };
                (speed, spec, Some(band_label((lo, hi))))
            })
            .collect();
        let id = self.wind_rose_graph(Template::WindRoseRaw, x, name, bands)?;
        if let Some(layer) = self.graph_mut(id).and_then(|g| g.layers.first_mut()) {
            if options.calm_circle
                && let Coords::Polar(p) = &mut layer.coords
            {
                p.hole = CALM_CIRCLE;
            }
            if options.percent {
                layer.y_axis.tick_suffix = "%".into();
            }
        }
        self.add_wind_rose_sheet(book_id, &table, options);
        Ok(id)
    }

    fn wind_rose_graph(
        &mut self,
        template: Template,
        x: ColumnId,
        name: String,
        bands: Vec<(ColumnId, WindRoseSpec, Option<String>)>,
    ) -> Result<WindowId, ProjectError> {
        let id = self.add_graph(template);
        for (k, (column, spec, label)) in bands.into_iter().enumerate() {
            self.add_plot_xy(id, 0, Some(x), column, None)?;
            let plot = self.graph_mut(id).and_then(|g| g.layers[0].plots.last_mut()).expect("a plot was just added");
            plot.kind = PlotKind::WindRose;
            plot.auto_color = false;
            plot.symbol.color = BAND_COLORS[k % BAND_COLORS.len()];
            plot.line.color = Color::BLACK;
            plot.line.width_pt = 0.5;
            plot.label = label;
            plot.decor.wind_rose = Some(spec);
        }
        if let Some(g) = self.graph_mut(id) {
            g.long_name = name;
            // Origin 2016 lists the fastest band (the last plot) first (measured, T324/T327).
            let n = g.layers[0].plots.len();
            g.layers[0].legend.text =
                Some((1..=n).rev().map(|k| format!("\\l({k}) %({k})")).collect::<Vec<_>>().join("\n"));
            debug_assert!(matches!(g.layers[0].coords, Coords::Polar(_)));
        }
        Ok(id)
    }

    /// Origin's `WindRose` sheet (measured, Origin 2016): Bin Centers, one column per speed band with the
    /// band as its comment, and Calm last. The subtotal columns are Argos's layout.
    fn add_wind_rose_sheet(&mut self, book: WindowId, table: &WindRoseTable, options: &WindRoseOptions) {
        let Some(sheets) = self.workbook(book).map(|b| &b.sheets) else { return };
        let mut ws = Worksheet::new(free_sheet_name(sheets, "WindRose"));
        let quantity = if options.percent { "Percent Frequency" } else { "Count" };
        let mut columns =
            vec![(Designation::X, ColumnData::numeric(table.centres.clone()), "Bin Centers", String::new())];
        for (band, values) in table.bands.iter().zip(&table.values) {
            columns.push((Designation::Y, ColumnData::numeric(values.clone()), quantity, band_label(*band)));
        }
        let subtotal_name = format!("Subtotal {quantity}");
        if options.subtotal {
            let labels = table.bands.iter().map(|&b| band_label(b)).collect();
            let sums = table.values.iter().map(|v| v.iter().sum()).collect();
            columns.push((Designation::Label, ColumnData::text(labels), "Speed Interval", String::new()));
            columns.push((Designation::Disregard, ColumnData::numeric(sums), &subtotal_name, String::new()));
        }
        columns.push((Designation::Y, ColumnData::numeric(table.calms.clone()), "Calm", String::new()));
        for (designation, data, long_name, comment) in columns {
            let id = self.new_column_id();
            let short = ws.next_short_name();
            ws.columns.push(Column::new(id, short, designation, data).with_labels(long_name, "", &comment));
        }
        if let Some(b) = self.workbook_mut(book) {
            b.sheets.push(ws);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::column::{ColumnData, Designation};

    #[test]
    fn sectors_are_centred_on_north_and_bands_take_a_1_2_5_step() {
        assert_eq!(sector_of(0.0, 16), Some(0));
        assert_eq!(sector_of(11.0, 16), Some(0));
        assert_eq!(sector_of(12.0, 16), Some(1));
        assert_eq!(sector_of(355.0, 16), Some(0));
        assert_eq!(sector_of(-90.0, 16), Some(12));
        // Origin's steps and bands (measured).
        assert_eq!(band_step(8.5), 2.0);
        assert_eq!(band_step(25.5), 5.0);
        assert!((band_step(0.85) - 0.2).abs() < 1e-12);
        assert_eq!(raw_bands(8.5), vec![(0.0, 2.0), (2.0, 4.0), (4.0, 6.0), (6.0, 8.0), (8.0, 10.0), (10.0, OPEN_TOP)]);
        assert_eq!(raw_bands(25.5).len(), 7, "0-5 ... 25-30 and >= 30");
    }

    #[test]
    fn the_published_bands_come_out_letter_for_letter() {
        // OriginLab's page of plot_windrose: ymin 7.5, ymax 10.5, inc 0.6, and the legend in its picture.
        let o = WindRoseOptions {
            minimum: Some(7.5),
            maximum: Some(10.5),
            bins: WindBins::Increment(Some(0.6)),
            ..WindRoseOptions::default()
        };
        let labels: Vec<String> = o.bands(10.2).unwrap().into_iter().map(band_label).collect();
        assert_eq!(labels, ["7.5 - 8.1", "8.1 - 8.7", "8.7 - 9.3", "9.3 - 9.9", "9.9 - 10.5", ">= 10.5"]);
        // A value on an edge that is computed, 7.5 + 4 x 0.6, goes to the upper band.
        assert_eq!(o.bands(10.2).unwrap()[4].0, 9.9);
        // A maximum that is no whole number of steps ends the last closed band.
        let o =
            WindRoseOptions { maximum: Some(5.0), bins: WindBins::Increment(Some(2.0)), ..WindRoseOptions::default() };
        assert_eq!(o.bands(9.0).unwrap(), vec![(0.0, 2.0), (2.0, 4.0), (4.0, 5.0), (5.0, OPEN_TOP)]);
        let o = WindRoseOptions { bins: WindBins::Ends(vec![1.0, 2.5, 10.0]), ..WindRoseOptions::default() };
        assert_eq!(o.bands(9.0).unwrap(), vec![(0.0, 1.0), (1.0, 2.5), (2.5, 10.0), (10.0, OPEN_TOP)]);
    }

    #[test]
    fn options_that_cannot_be_used_say_why() {
        let d = WindRoseOptions::default();
        for (o, why) in [
            (WindRoseOptions { sectors: 1, ..d.clone() }, "sectors"),
            (WindRoseOptions { labels: 12, ..d.clone() }, "labels"),
            (WindRoseOptions { minimum: Some(-1.0), ..d.clone() }, "minimum"),
            (WindRoseOptions { maximum: Some(0.0), ..d.clone() }, "maximum"),
            (WindRoseOptions { bins: WindBins::Increment(Some(0.0)), ..d.clone() }, "increment"),
            (WindRoseOptions { bins: WindBins::Increment(Some(1e-6)), ..d.clone() }, "larger increment"),
            (WindRoseOptions { bins: WindBins::Ends(vec![]), ..d.clone() }, "bin ends"),
            (WindRoseOptions { bins: WindBins::Ends(vec![2.0, 2.0]), ..d.clone() }, "rise"),
            (WindRoseOptions { bins: WindBins::Ends(vec![f64::NAN]), ..d.clone() }, "numbers"),
            (WindRoseOptions { maximum: Some(3.0), bins: WindBins::Ends(vec![2.0]), ..d.clone() }, "maximum"),
        ] {
            let e = o.bands(9.0).unwrap_err();
            assert!(e.contains(why), "{e}");
        }
    }

    #[test]
    fn data_without_a_record_and_bands_of_no_width_are_refused() {
        let d = WindRoseOptions::default();
        for (dirs, speeds) in [(vec![f64::NAN; 3], vec![1.0, 3.0, 5.0]), (vec![0.0, 90.0], vec![-1.0, -3.0])] {
            let e = table(&dirs, &speeds, &d).unwrap_err();
            assert!(e.starts_with("no row has a direction"), "{e}");
        }
        // Calms alone are records.
        assert_eq!(table(&[0.0, 90.0], &[0.0, 0.0], &d).unwrap().total, 2);
        // 1000000 + k x 0.000001 is 1000000 at 12 digits.
        let o = WindRoseOptions {
            minimum: Some(1e6),
            maximum: Some(1_000_000.000_004),
            bins: WindBins::Increment(Some(1e-6)),
            ..d.clone()
        };
        let e = o.bands(1_000_000.000_003_5).unwrap_err();
        assert_eq!(e, "the increment is too small for these speeds");
        let o = WindRoseOptions { bins: WindBins::Ends(vec![1e6, 1_000_000.000_001]), ..d };
        assert_eq!(o.bands(9.0).unwrap_err(), "the bin ends are too close to tell apart");
    }

    /// Directions and speeds on sector and band edges; the numbers are numpy.histogram2d's (numpy 2, run by
    /// the builder) on `(direction + 11.25) % 360` with edges every 22.5 and speed edges 0, 2, 4, 6, 8, 10, 12, inf,
    /// the speeds of 0 and the row without a direction left out.
    #[test]
    fn the_table_is_the_two_dimensional_histogram() {
        let dirs = [0.0, 11.25, 33.75, 348.75, 90.0, 90.0, 180.0, 270.0, 45.0, 200.0, f64::NAN];
        let speeds = [2.0, 1.9, 4.0, 8.0, 10.0, 0.0, 9.0, 5.0, 0.5, f64::NAN, 3.0];
        let t = table(&dirs, &speeds, &WindRoseOptions::default()).unwrap();
        let rows: Vec<Vec<(usize, f64)>> = t
            .values
            .iter()
            .map(|v| v.iter().enumerate().filter(|(_, c)| **c > 0.0).map(|(k, c)| (k, *c)).collect())
            .collect();
        assert_eq!(
            rows,
            [
                vec![(1, 1.0), (2, 1.0)],
                vec![(0, 1.0)],
                vec![(2, 1.0), (12, 1.0)],
                vec![],
                vec![(0, 1.0), (8, 1.0)],
                vec![(4, 1.0)],
                vec![]
            ]
        );
        assert_eq!((t.total, t.calms.iter().sum::<f64>(), t.calms[4], t.below), (9, 1.0, 1.0, 0));
        // Percent of all records, calms included.
        let p = table(&dirs, &speeds, &WindRoseOptions { percent: true, ..WindRoseOptions::default() }).unwrap();
        let sum: f64 = p.values.iter().flatten().chain(&p.calms).sum();
        assert!((sum - 100.0).abs() < 1e-12, "{sum}");
        assert!((p.values[0][1] - 100.0 / 9.0).abs() < 1e-12);
        // Blowing To turns every direction half round.
        let to = table(&dirs, &speeds, &WindRoseOptions { blowing_to: true, ..WindRoseOptions::default() }).unwrap();
        assert_eq!((to.values[1][8], to.calms[12]), (1.0, 1.0));
        // Speeds above 0 but below the minimum are in no column and counted as such.
        let low = table(&dirs, &speeds, &WindRoseOptions { minimum: Some(3.0), ..WindRoseOptions::default() }).unwrap();
        assert_eq!((low.below, low.total), (3, 9));
    }

    #[test]
    fn raw_data_writes_the_wind_rose_sheet_of_origin() {
        let mut p = Project::new();
        let b = p.add_workbook("");
        p.add_column(b, 0, Designation::X, ColumnData::numeric(vec![0.0, 90.0, 180.0])).unwrap();
        let s = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![0.0, 5.0, 8.5])).unwrap();
        p.plot_columns(Template::WindRoseRaw, &[s]).unwrap();
        let sheet = &p.workbook(b).unwrap().sheets[1];
        assert_eq!(sheet.name, "WindRose1");
        let names: Vec<&str> = sheet.columns.iter().map(|c| c.long_name.as_str()).collect();
        assert_eq!(names, ["Bin Centers", "Count", "Count", "Count", "Count", "Count", "Count", "Calm"]);
        assert_eq!((sheet.columns[1].comments.as_str(), sheet.columns[6].comments.as_str()), ("0 - 2", ">= 10"));
        assert_eq!(sheet.columns[0].data.len(), 16);
        assert_eq!(sheet.columns[7].numeric().unwrap()[0], 1.0, "the calm north");
        let o = WindRoseOptions { percent: true, subtotal: true, calm_circle: true, ..WindRoseOptions::default() };
        let g = p.plot_wind_rose_raw(&[s], &o).unwrap();
        let layer = &p.graph(g).unwrap().layers[0];
        assert_eq!((layer.coords.polar().unwrap().hole, layer.y_axis.tick_suffix.as_str()), (CALM_CIRCLE, "%"));
        let sheet = &p.workbook(b).unwrap().sheets[2];
        assert_eq!(sheet.name, "WindRose2");
        let names: Vec<&str> = sheet.columns.iter().map(|c| c.long_name.as_str()).collect();
        assert_eq!(&names[7..], ["Speed Interval", "Subtotal Percent Frequency", "Calm"]);
        let sum: f64 = sheet.columns[8].numeric().unwrap().iter().sum();
        assert!((sum - 200.0 / 3.0).abs() < 1e-12, "one of the three records is calm: {sum}");
    }

    #[test]
    fn raw_data_makes_six_bands_and_binned_data_one_per_column() {
        let mut p = Project::new();
        let b = p.add_workbook("");
        let x = p.add_column(b, 0, Designation::X, ColumnData::numeric(vec![0.0, 90.0, 180.0, 270.0])).unwrap();
        let s = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![1.0, 5.0, 9.0, 11.5])).unwrap();
        let f = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![2.0, 3.0, 4.0, 5.0])).unwrap();
        assert!(p.plot_wind_rose(Template::WindRoseRaw, &[s, f]).is_err());
        let g = p.plot_columns(Template::WindRoseRaw, &[s]).unwrap();
        let graph = p.graph(g).unwrap();
        let plots = &graph.layers[0].plots;
        assert_eq!(plots.len(), 7, "top 11.5: six bands of 2 and >= 12");
        assert!(plots.iter().all(|pl| pl.kind == PlotKind::WindRose && pl.x == Some(x) && pl.y == s));
        assert_eq!(plots[0].label.as_deref(), Some("0 - 2"));
        assert_eq!(plots[6].label.as_deref(), Some(">= 12"));
        assert_eq!(plots[0].symbol.color, Color::BLACK, "Origin's first band colour");
        let legend = graph.layers[0].legend.text.as_deref().unwrap_or_default();
        assert!(legend.starts_with("\\l(7) %(7)\n") && legend.ends_with("\\l(1) %(1)"), "fastest band first: {legend}");
        let polar = graph.layers[0].coords.polar().unwrap();
        assert!(polar.clockwise && polar.zero_deg == 90.0, "north up, clockwise");
        let g = p.plot_columns(Template::WindRoseBinned, &[s, f]).unwrap();
        let plots = &p.graph(g).unwrap().layers[0].plots;
        assert_eq!(plots.len(), 2);
        assert_eq!((plots[1].y, plots[1].symbol.color), (f, BAND_COLORS[1]));
    }
}
