//! The Integrate gadget of a graph window (Origin's Gadgets > Integrate): a yellow range over one
//! plot whose edges and body can be dragged; the area between the curve and the baseline inside
//! the range is shaded and its value shown at the top of the range, live. The right-click menu
//! switches the baseline (zero, or the straight line through the end points of the range), writes
//! the result to a sheet ("New Output", the analysis tool Integrate with the same rows) and closes
//! the gadget.
//!
//! Argos starts the gadget at once on the active plot over the middle half of the X axis, where
//! Origin first shows a settings dialog; the settings are in the right-click menu instead.
//!
//! The Rise Time gadget (T138, Gadgets > Rise Time) uses the same range (opening at 20 % to 70 % of the
//! axis): it draws the curve's low and high state levels inside the range, marks where the curve crosses 10 % and
//! 90 % of the step between them and shows the rise time (or fall time) and the rise range
//! (`argos_calc::risetime`; settings, window and output in `gadget_rise`).
//!
//! The Intersect gadget (T139, Gadgets > Intersect) marks where its plot crosses the
//! layer's other plots inside its rectangle (X and Y ends, opening over the middle 60 % of both axes) and writes each point's X and Y beside it
//! (`argos_calc::curves::intersections`).
//!
//! The Quick Peaks gadget (T140, Gadgets > Quick Peaks, measured) builds a 2nd derivative baseline (8
//! anchors, lines) on the curve inside the range, finds the local maxima (5 points, both directions)
//! whose height above it is at least 20 % of the largest, shades each peak's area, draws the baseline and
//! writes each peak's X above it; "New Output" appends the peaks to the QkPeak workbook's Result sheet.
//!
//! The Quick Sigmoidal Fit gadget (T141, Gadgets > Quick Sigmoidal Fit, measured) fits Boltzmann (or the
//! function chosen in its menu) to the rows inside the range, draws the fit curve in blue and the asymptotes
//! A1 and A2 in red, and labels the function, parameters and derived quantities; "New Output" appends the
//! fit curve to the source sheet and the report to the Results Log.
//!
//! The FFT gadget (T142, Gadgets > FFT, measured) opens over X 0 to 10 (not a part of the axis) and takes the rows
//! strictly inside the range at their mean X step; their one-sided amplitude spectrum (`argos_calc::fft::fft_spectrum`,
//! Analysis > FFT's defaults) is shown in a floating FFTPREVIEW window with Origin's options Rescale, Log Scale and
//! Keep DC Offset. The range itself shows no label.
//!
//! The Statistics gadget (T143, Gadgets > Statistics, measured 2026-12-08) shows the count, mean and
//! standard deviation of the Y values strictly inside the range and draws the mean line; the Quick Fit
//! gadget (T143, Gadgets > Quick Fit, linear only) fits a straight line to them by least squares, draws it
//! over the rows used and shows intercept, slope and X intercept.

use crate::actions::Action;
use crate::buttons::{PushButton as _, push};
use crate::menus::{self, MenuContext};
use argos_calc::integrate::{AreaType, IntegrateOptions, IntegrateResult, integrate};
use argos_core::fitting::FitModel;
use argos_core::fitting::find_xy::SavedCurve;
use argos_core::{Project, WindowId};
use argos_fit::bands::FittedParameters;
use argos_fit::find_xy::DataRange;
use argos_plot::LayerGeometry;
use eframe::egui::{self, Color32, Pos2, Rect, Sense, Stroke};

/// Which gadget the range belongs to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GadgetKind {
    #[default]
    Integrate,
    /// Gadgets > Rise Time (T138).
    RiseTime,
    /// Gadgets > Intersect (T139).
    Intersect,
    /// Gadgets > Quick Peaks (T140).
    QuickPeaks,
    /// Gadgets > Quick Sigmoidal Fit (T141).
    Sigmoid,
    /// Gadgets > FFT (T142).
    Fft,
    /// Gadgets > Statistics (T143).
    Statistics,
    /// Gadgets > Quick Fit, a straight line (T143).
    QuickFit,
    /// Gadgets > Vertical Cursor (T144): the range is a thin band whose centre is the cursor.
    VerticalCursor,
    /// Gadgets > Differentiate (T145).
    Differentiate,
    /// Gadgets > Interpolate (T145).
    Interpolate,
    /// Gadgets > Cluster (T146): the range is a rectangle (`y0`..`y1` as well).
    Cluster,
    /// Gadgets > 2D Integrate (T189): a rectangle over a heat map or contour plot; the volume under
    /// the surface inside it, from a zero base.
    Integrate2d,
}

/// The interpolation methods of the Interpolate gadget's settings (T145, measured): Origin's list is Linear (the
/// default), Cubic Spline, Cubic B-Spline and Akima Spline.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InterpKind {
    #[default]
    Linear,
    CubicSpline,
    BSpline,
    Akima,
}

impl InterpKind {
    pub const ALL: [InterpKind; 4] =
        [InterpKind::Linear, InterpKind::CubicSpline, InterpKind::BSpline, InterpKind::Akima];

    /// The name in Origin's Method list.
    pub fn name(self) -> &'static str {
        match self {
            InterpKind::Linear => "Linear",
            InterpKind::CubicSpline => "Cubic Spline",
            InterpKind::BSpline => "Cubic B-Spline",
            InterpKind::Akima => "Akima Spline",
        }
    }

    fn method(self) -> argos_calc::interp::InterpMethod {
        use argos_calc::interp::InterpMethod as M;
        match self {
            InterpKind::Linear => M::Linear,
            InterpKind::CubicSpline => M::CubicSpline,
            InterpKind::BSpline => M::BSpline,
            InterpKind::Akima => M::Akima,
        }
    }
}

/// The settings of the Differentiate and Interpolate gadgets (T145, measured defaults).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DiffInterp {
    /// Differentiate: Derivative Order, 1 to 9 (default 1).
    pub order: usize,
    /// Differentiate: Savitzky-Golay Smooth (off), its Polynomial Order (2) and Points of Window (10).
    pub smooth: bool,
    pub poly: usize,
    pub window: usize,
    /// Interpolate: Method (Linear) and Number of Points (100).
    pub method: InterpKind,
    pub npts: usize,
}

impl Default for DiffInterp {
    fn default() -> Self {
        DiffInterp { order: 1, smooth: false, poly: 2, window: 10, method: InterpKind::Linear, npts: 100 }
    }
}

/// What the 2D Integrate gadget shows (T189): of the grid cells whose centres are inside the
/// rectangle, how many, the least, greatest, mean, standard deviation and sum of Z, and the volume
/// (the sum of Z times the area of a cell).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Volume {
    pub n: usize,
    pub min: f64,
    pub max: f64,
    pub mean: f64,
    pub sd: f64,
    pub sum: f64,
    pub volume: f64,
    /// The full width at half maximum along X and along Y through the highest cell (T203); NaN when
    /// the values do not fall below half the maximum on both sides inside the region.
    pub fwhm_x: f64,
    pub fwhm_y: f64,
}

/// The column names of the 2D Integrate gadget's output table (T198), one row per New Output.
pub const VOLUME_COLUMNS: [&str; 13] =
    ["X From", "X To", "Y From", "Y To", "Volume", "N", "Mean", "SD", "Min", "Max", "Sum", "FWHM X", "FWHM Y"];

/// The long name of the workbook that collects the 2D Integrate gadget's outputs (T198).
pub const VOLUME_BOOK: &str = "2D Integrate Results";

impl Integrator {
    /// The 2D Integrate gadget's numbers for its rectangle (T198), `None` without a field or cells.
    pub fn volume(&self, project: &Project, graph: WindowId) -> Option<Volume> {
        let layer = project.graph(graph)?.layers.get(self.layer)?;
        let (cells, area) = argos_plot::field_cells(project, layer)?;
        volume_in(&cells, area, (self.x0, self.x1), (self.y0, self.y1), self.circle, self.end_point_baseline)
    }
}

/// The long name of the workbook the Interpolate gadget's New Output writes to (T145, measured: workbook
/// "Interpolate", sheet "Result").
pub const INTERPOLATE_BOOK: &str = "Interpolate";
pub const INTERPOLATE_SHEET: &str = "Result";

/// Interpolate's New Output (T145, measured): the curve as an X column "Interpolated X1" and a Y column "Interpolated Y1"
/// commented `Linear interp of "Y"`, in the Result sheet of the workbook Interpolate (made the first time; a later
/// output adds a pair numbered 2, 3 ..., which Origin was not asked). Returns the workbook.
pub fn write_interpolation(p: &mut Project, plot: &str, method: InterpKind, curve: &[(f64, f64)]) -> WindowId {
    use argos_core::{ColumnData, Designation};
    let existing = p.workbooks().find(|b| b.long_name == INTERPOLATE_BOOK).map(|b| b.id);
    let book = match existing {
        Some(book) => book,
        None => {
            let book = p.add_workbook(INTERPOLATE_BOOK);
            if let Some(b) = p.workbook_mut(book)
                && let Some(s) = b.sheets.first_mut()
            {
                s.name = INTERPOLATE_SHEET.to_string();
                s.columns.clear();
            }
            book
        }
    };
    let pairs = p.workbook(book).and_then(|b| b.sheets.first()).map_or(0, |s| s.columns.len() / 2) + 1;
    let xs: Vec<f64> = curve.iter().map(|c| c.0).collect();
    let ys: Vec<f64> = curve.iter().map(|c| c.1).collect();
    for (k, (designation, data)) in
        [(Designation::X, ColumnData::numeric(xs)), (Designation::Y, ColumnData::numeric(ys))].into_iter().enumerate()
    {
        if let Ok(id) = p.add_column(book, 0, designation, data)
            && let Some(c) = p.column_mut(id)
        {
            if k == 0 {
                c.long_name = format!("Interpolated X{pairs}");
            } else {
                c.long_name = format!("Interpolated Y{pairs}");
                c.comments = format!("{} interp of \"{plot}\"", method.name());
            }
        }
    }
    book
}

/// Adds a row with the rectangle and its [`Volume`] to the workbook named [`VOLUME_BOOK`], made with
/// [`VOLUME_COLUMNS`] the first time (T198). Returns the workbook.
pub fn write_volume(p: &mut Project, rect: [f64; 4], v: &Volume) -> WindowId {
    use argos_core::{ColumnData, Designation};
    let existing = p.workbooks().find(|b| b.long_name == VOLUME_BOOK).map(|b| b.id);
    let book = match existing {
        Some(book) => book,
        None => {
            let book = p.add_workbook(VOLUME_BOOK);
            for (k, name) in VOLUME_COLUMNS.iter().enumerate() {
                let designation = if k == 0 { Designation::X } else { Designation::Y };
                if let Ok(id) = p.add_column(book, 0, designation, ColumnData::numeric(Vec::new()))
                    && let Some(c) = p.column_mut(id)
                {
                    c.long_name = (*name).to_string();
                }
            }
            book
        }
    };
    let row = [
        rect[0], rect[1], rect[2], rect[3], v.volume, v.n as f64, v.mean, v.sd, v.min, v.max, v.sum, v.fwhm_x, v.fwhm_y,
    ];
    let ids: Vec<argos_core::ColumnId> = p
        .workbook(book)
        .and_then(|b| b.sheets.first())
        .map(|s| s.columns.iter().map(|c| c.id).collect())
        .unwrap_or_default();
    for (id, value) in ids.into_iter().zip(row) {
        if let Some(c) = p.column_mut(id) {
            let mut values = c.numeric().map(<[f64]>::to_vec).unwrap_or_default();
            values.push(value);
            c.data = ColumnData::numeric(values);
        }
    }
    book
}

/// [`Volume`] of `cells` (X, Y, Z) whose X is between `x0` and `x1` and Y between `y0` and `y1` (either
/// order, ends included), or with `circle` inside the ellipse that fills that rectangle (T201, its
/// edge included); `None` when no cell is inside.
pub fn volume_in(
    cells: &[[f64; 3]],
    area: f64,
    (x0, x1): (f64, f64),
    (y0, y1): (f64, f64),
    circle: bool,
    plane: bool,
) -> Option<Volume> {
    let inside = |v: f64, a: f64, b: f64| v >= a.min(b) && v <= a.max(b);
    let (cx, cy, rx, ry) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0, (x1 - x0).abs() / 2.0, (y1 - y0).abs() / 2.0);
    let in_ellipse =
        |x: f64, y: f64| rx > 0.0 && ry > 0.0 && ((x - cx) / rx).powi(2) + ((y - cy) / ry).powi(2) <= 1.0 + 1e-12;
    let picked: Vec<[f64; 3]> = cells
        .iter()
        .filter(|p| if circle { in_ellipse(p[0], p[1]) } else { inside(p[0], x0, x1) && inside(p[1], y0, y1) })
        .copied()
        .collect();
    let z: Vec<f64> = picked.iter().map(|p| p[2]).collect();
    let n = z.len();
    if n == 0 {
        return None;
    }
    let sum: f64 = z.iter().sum();
    let mean = sum / n as f64;
    let sd = if n > 1 { (z.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / (n - 1) as f64).sqrt() } else { 0.0 };
    let (min, max) = z.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| (a.min(*v), b.max(*v)));
    // With a base plane (T206) the volume and FWHM use the height above it; the statistics stay of Z.
    let base = if plane { boundary_plane(&picked) } else { None };
    let height: Vec<[f64; 3]> = match base {
        Some((a, b, c)) => picked.iter().map(|p| [p[0], p[1], p[2] - (a + b * p[0] + c * p[1])]).collect(),
        None => picked.clone(),
    };
    let volume = height.iter().map(|p| p[2]).sum::<f64>() * area;
    let top = height.iter().map(|p| p[2]).fold(f64::NEG_INFINITY, f64::max);
    let picked = height;
    // FWHM (T203): along the row and the column of the highest cell.
    let peak = picked.iter().max_by(|a, b| a[2].total_cmp(&b[2])).copied().expect("n > 0");
    let line = |along: usize| -> Vec<(f64, f64)> {
        let across = 1 - along;
        let mut v: Vec<(f64, f64)> =
            picked.iter().filter(|p| p[across] == peak[across]).map(|p| (p[along], p[2])).collect();
        v.sort_by(|a, b| a.0.total_cmp(&b.0));
        v
    };
    Some(Volume {
        n,
        min,
        max,
        mean,
        sd,
        sum,
        volume,
        fwhm_x: fwhm(&line(0), top / 2.0),
        fwhm_y: fwhm(&line(1), top / 2.0),
    })
}

/// The least-squares plane `z = a + b x + c y` through the boundary of `cells` (T206): in each row
/// its first and last cell, in each column its lowest and highest. `None` when those cells do not
/// fix a plane (fewer than three, or all on one line).
pub fn boundary_plane(cells: &[[f64; 3]]) -> Option<(f64, f64, f64)> {
    let ends = |along: usize| {
        let across = 1 - along;
        let mut by_line: std::collections::BTreeMap<u64, (usize, usize)> = std::collections::BTreeMap::new();
        for (i, p) in cells.iter().enumerate() {
            let e = by_line.entry((p[across] + 0.0).to_bits()).or_insert((i, i));
            if p[along] < cells[e.0][along] {
                e.0 = i;
            }
            if p[along] > cells[e.1][along] {
                e.1 = i;
            }
        }
        by_line.into_values().flat_map(|(a, b)| [a, b]).collect::<Vec<usize>>()
    };
    let mut edge: Vec<usize> = ends(0).into_iter().chain(ends(1)).collect();
    edge.sort_unstable();
    edge.dedup();
    if edge.len() < 3 {
        return None;
    }
    // Normal equations of the fit, solved by Cramer's rule.
    let (mut s, mut sx, mut sy, mut sxx, mut sxy, mut syy, mut sz, mut sxz, mut syz) =
        (0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    for &i in &edge {
        let [x, y, z] = cells[i];
        s += 1.0;
        sx += x;
        sy += y;
        sxx += x * x;
        sxy += x * y;
        syy += y * y;
        sz += z;
        sxz += x * z;
        syz += y * z;
    }
    let det3 = |m: [[f64; 3]; 3]| {
        m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1]) - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
            + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
    };
    let m = [[s, sx, sy], [sx, sxx, sxy], [sy, sxy, syy]];
    let d = det3(m);
    let scale = (s * sxx * syy).abs().max(1e-300);
    if d.abs() <= 1e-12 * scale {
        return None;
    }
    let col = |k: usize| {
        let mut n = m;
        for (row, v) in [sz, sxz, syz].into_iter().enumerate() {
            n[row][k] = v;
        }
        det3(n) / d
    };
    Some((col(0), col(1), col(2)))
}

/// The width of the run around the highest point of `points` (position, value; sorted by position)
/// that stays at or above `half`, with the ends found linearly between neighbours (T203); NaN when
/// the values do not drop below `half` on both sides.
pub fn fwhm(points: &[(f64, f64)], half: f64) -> f64 {
    let Some(top) = points.iter().enumerate().max_by(|a, b| a.1.1.total_cmp(&b.1.1)).map(|(i, _)| i) else {
        return f64::NAN;
    };
    let cross = |a: (f64, f64), b: (f64, f64)| a.0 + (half - a.1) / (b.1 - a.1) * (b.0 - a.0);
    let left = (0..top).rev().find(|&i| points[i].1 < half).map(|i| cross(points[i], points[i + 1]));
    let right = (top + 1..points.len()).find(|&i| points[i].1 < half).map(|i| cross(points[i - 1], points[i]));
    match (left, right) {
        (Some(l), Some(r)) => r - l,
        _ => f64::NAN,
    }
}

/// The options of the FFT gadget's preview window, all on when it opens (measured: Rescale, Log Scale and
/// Keep DC Offset).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FftView {
    pub rescale: bool,
    pub log: bool,
    pub keep_dc: bool,
}

impl Default for FftView {
    fn default() -> Self {
        FftView { rescale: true, log: true, keep_dc: true }
    }
}

/// What the preview plots (frequency across, amplitude up) and the axis ranges it shows.
#[derive(Clone, Debug, PartialEq)]
pub struct FftPlot {
    pub x: Vec<f64>,
    pub y: Vec<f64>,
    /// X axis from 0 to the largest frequency plus a tenth.
    pub x_axis: (f64, f64),
    /// Y axis: with Log Scale the smallest and largest positive amplitude each widened by a factor of 2.35,
    /// else from 0 to twice the largest amplitude rounded up to one significant digit (1.957 gave 4).
    pub y_axis: (f64, f64),
}

/// Origin's preview of the spectrum: without Keep DC Offset the zero frequency's amplitude is set to 0 (in
/// the preview's sheet too), with Log Scale rows of 0 are not drawn and do not count for the Y axis.
pub fn fft_plot(frequency: &[f64], amplitude: &[f64], view: FftView) -> Option<FftPlot> {
    let mut y = amplitude.to_vec();
    if !view.keep_dc
        && let Some(first) = y.first_mut()
    {
        *first = 0.0;
    }
    let x = frequency.to_vec();
    let fmax = x.iter().copied().fold(0.0, f64::max);
    let drawn = y.iter().copied().filter(|v| v.is_finite() && (*v > 0.0 || !view.log));
    let (lo, hi) = drawn.fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| (a.min(v), b.max(v)));
    if !(fmax > 0.0 && hi.is_finite() && hi > 0.0) {
        return None;
    }
    let y_axis = if view.log { (lo / FFT_LOG_PAD, hi * FFT_LOG_PAD) } else { (0.0, round_up_one_digit(2.0 * hi)) };
    Some(FftPlot { x, y, x_axis: (0.0, fmax * 1.1), y_axis })
}

/// `v` rounded up to one significant digit (3.91 to 4, 5.97 to 6, 0.032 to 0.04).
fn round_up_one_digit(v: f64) -> f64 {
    let p = 10f64.powi(v.log10().floor() as i32);
    ((v / p) * (1.0 - 1e-12)).ceil() * p
}

/// The factor the preview widens a logarithmic Y axis by (measured: 6E-5 to 7 around 1.4E-4 to 3.0).
pub const FFT_LOG_PAD: f64 = 2.35;

/// The floating FFTPREVIEW window (Origin shows the spectrum in its own graph window): the amplitude against
/// the frequency of the range's rows on a yellow ground, with the three options in its corner.
fn fft_preview(ctx: &egui::Context, graph: WindowId, spectrum: Option<&(Vec<f64>, Vec<f64>)>) {
    let key = egui::Id::new(("fft_preview_view", graph.0));
    let mut view = ctx.data_mut(|d| d.get_temp::<FftView>(key)).unwrap_or_default();
    egui::Window::new("FFTPREVIEW")
        .id(egui::Id::new(("fft_preview", graph.0)))
        .default_size([520.0, 260.0])
        .default_pos([60.0, 80.0])
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.checkbox(&mut view.rescale, "Rescale");
                ui.checkbox(&mut view.log, "Log Scale");
                ui.checkbox(&mut view.keep_dc, "Keep DC Offset");
            });
            let (rect, _) = ui.allocate_exact_size(egui::vec2(500.0, 200.0), Sense::hover());
            let painter = ui.painter_at(rect);
            let ground = rect.shrink2(egui::vec2(46.0, 14.0));
            painter.rect_filled(ground, 0.0, Color32::from_rgb(255, 255, 153));
            painter.rect_stroke(ground, 0.0, Stroke::new(1.0_f32, Color32::BLACK), egui::StrokeKind::Inside);
            let plot = spectrum.and_then(|(f, a)| fft_plot(f, a, view));
            let Some(p) = plot else {
                painter.text(
                    ground.center(),
                    egui::Align2::CENTER_CENTER,
                    "Too few points in the range",
                    egui::FontId::proportional(12.0),
                    Color32::DARK_GRAY,
                );
                return;
            };
            let (ya, yb) = if view.log { (p.y_axis.0.log10(), p.y_axis.1.log10()) } else { p.y_axis };
            let px = |xv: f64| ground.left() + ((xv - p.x_axis.0) / (p.x_axis.1 - p.x_axis.0)) as f32 * ground.width();
            let py = |yv: f64| {
                let v = if view.log { yv.log10() } else { yv };
                ground.bottom() - ((v - ya) / (yb - ya)) as f32 * ground.height()
            };
            let font = egui::FontId::proportional(10.0);
            let step = argos_plot::ticks::nice_step(p.x_axis.1 / 5.0);
            let mut t = 0.0;
            while t <= p.x_axis.1 {
                painter.text(
                    Pos2::new(px(t), ground.bottom() + 2.0),
                    egui::Align2::CENTER_TOP,
                    argos_core::format::format_general(t, 4),
                    font.clone(),
                    Color32::BLACK,
                );
                t += step;
            }
            if view.log {
                for k in (ya.ceil() as i32)..=(yb.floor() as i32) {
                    painter.text(
                        Pos2::new(ground.left() - 3.0, py(10f64.powi(k))),
                        egui::Align2::RIGHT_CENTER,
                        argos_core::format::format_general(10f64.powi(k), 4),
                        font.clone(),
                        Color32::BLACK,
                    );
                }
            } else {
                let ystep = argos_plot::ticks::nice_step(p.y_axis.1 / 4.0);
                let mut t = 0.0;
                while t <= p.y_axis.1 {
                    painter.text(
                        Pos2::new(ground.left() - 3.0, py(t)),
                        egui::Align2::RIGHT_CENTER,
                        argos_core::format::format_general(t, 4),
                        font.clone(),
                        Color32::BLACK,
                    );
                    t += ystep;
                }
            }
            painter.text(
                Pos2::new(ground.center().x, rect.bottom()),
                egui::Align2::CENTER_BOTTOM,
                "Frequency",
                egui::FontId::proportional(11.0),
                Color32::BLACK,
            );
            let pts: Vec<Pos2> =
                p.x.iter()
                    .zip(&p.y)
                    .filter(|(_, yv)| yv.is_finite() && (**yv > 0.0 || !view.log))
                    .map(|(xv, yv)| Pos2::new(px(*xv), py(*yv).clamp(ground.top(), ground.bottom())))
                    .collect();
            painter.add(egui::Shape::line(pts, Stroke::new(1.0_f32, Color32::BLACK)));
        });
    ctx.data_mut(|d| d.insert_temp(key, view));
}

/// The Y of a polyline at `xv`: straight interpolation on the first segment that spans it.
pub fn y_at(x: &[f64], y: &[f64], xv: f64) -> Option<f64> {
    (0..x.len().min(y.len()).saturating_sub(1)).find_map(|i| {
        let (x0, x1, y0, y1) = (x[i], x[i + 1], y[i], y[i + 1]);
        let ok = [x0, x1, y0, y1].iter().all(|v| v.is_finite());
        let inside = (x0 <= xv && xv <= x1) || (x1 <= xv && xv <= x0);
        (ok && inside).then_some(if x1 == x0 { y0 } else { y0 + (y1 - y0) * (xv - x0) / (x1 - x0) })
    })
}

/// The finite (x, y) pairs of the rows inside a range.
fn points_in(x: &[f64], y: &[f64], x0: f64, x1: f64) -> Vec<(f64, f64)> {
    let Some((a, b)) = rows_in(x, x0, x1) else { return Vec::new() };
    x[a - 1..b]
        .iter()
        .zip(&y[a - 1..b])
        .map(|(u, v)| (*u, *v))
        .filter(|(u, v)| u.is_finite() && v.is_finite())
        .collect()
}

/// The Statistics gadget's numbers: count, mean, sample standard deviation, minimum, maximum.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RangeStats {
    pub n: usize,
    pub mean: f64,
    pub sd: f64,
    pub min: f64,
    pub max: f64,
}

/// Origin's list of sigmoidal functions for the Quick Sigmoidal Fit gadget (its Change Function menu, measured
/// 2026-12-08). The first one is the default. Functions the fitting library lacks are greyed in the menu.
pub const SIGMOID_FUNCTIONS: [&str; 24] = [
    "Boltzmann",
    "BiDoseResp",
    "BiHill",
    "BoltzIV",
    "DoubleBoltzmann",
    "DoseResp",
    "Hill",
    "Hill1",
    "Logistic",
    "Logistic5",
    "MichaelisMenten",
    "SGompertz",
    "Slogistic1",
    "Slogistic2",
    "Slogistic3",
    "SRichards1",
    "SRichards2",
    "SWeibull1",
    "SWeibull2",
    "BiPhasic",
    "OneSiteBind",
    "OneSiteComp",
    "TwoSiteBind",
    "TwoSiteComp",
];

/// A number as Origin's gadget labels print it (its "System" digits): up to five decimals with the trailing
/// zeros dropped, and scientific notation such as `8.38753E6` from one million up.
pub fn sigmoid_number(v: f64) -> String {
    if !v.is_finite() {
        return "--".to_string();
    }
    let trim = |s: String| -> String {
        if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s }
    };
    if v != 0.0 && v.abs() >= 1e6 {
        let e = format!("{v:.5e}");
        let (m, x) = e.split_once('e').unwrap_or((&e, "0"));
        return format!("{}E{x}", trim(m.to_string()));
    }
    let t = trim(format!("{v:.5}"));
    if t == "-0" { "0".to_string() } else { t }
}

/// The Quick Sigmoidal Fit result: the function, its fitted parameters (with their standard errors) and
/// derived quantities, and the fit statistics.
pub struct SigmoidFit {
    pub function: &'static str,
    pub names: Vec<String>,
    pub params: Vec<f64>,
    pub errors: Vec<f64>,
    /// The function's derived quantities (span, EC50, ...), in Origin's order.
    pub derived: Vec<(String, f64)>,
    pub reduced_chi_sqr: f64,
    pub adj_r_squared: f64,
    pub func: argos_fit::nlsf::FitFunction,
    /// The fit's report, for the Find X/Y table of the gadget (T779).
    pub report: argos_fit::FitReport,
}

impl SigmoidFit {
    /// A fitted parameter or derived quantity by name; NaN when the function has none.
    pub fn value(&self, name: &str) -> f64 {
        self.names
            .iter()
            .position(|n| n == name)
            .map(|i| self.params[i])
            .or_else(|| self.derived.iter().find(|(n, _)| n == name).map(|(_, v)| *v))
            .unwrap_or(f64::NAN)
    }

    /// The gadget's label: "Function = name", then the parameters and derived quantities, two to a line.
    pub fn label_lines(&self) -> Vec<String> {
        let mut lines = vec![format!("Function = {}", self.function)];
        let items: Vec<String> = self
            .names
            .iter()
            .zip(&self.params)
            .map(|(n, v)| (n.as_str(), *v))
            .chain(self.derived.iter().map(|(n, v)| (n.as_str(), *v)))
            .map(|(n, v)| format!("{n} = {}", sigmoid_number(v)))
            .collect();
        lines.extend(items.chunks(2).map(|c| c.join(", ")));
        lines
    }

    /// The Results Log report of New Output: parameters with errors, derived quantities and the statistics.
    pub fn report_lines(&self) -> Vec<String> {
        let mut lines = vec![format!("Equation: {}", self.func.equation), "Weighting: No Weighting".to_string()];
        for (n, v) in self.names.iter().zip(&self.params).zip(&self.errors).map(|((n, v), e)| (n, (*v, *e))) {
            lines.push(format!("  {n} = {} +/- {}", sigmoid_number(v.0), sigmoid_number(v.1)));
        }
        lines.extend(self.derived.iter().map(|(n, v)| format!("  {n} = {}", sigmoid_number(*v))));
        lines.push(format!("  Reduced Chi-Sqr = {}", sigmoid_number(self.reduced_chi_sqr)));
        lines.push(format!("  Adj. R-Square = {}", sigmoid_number(self.adj_r_squared)));
        lines
    }

    /// The fit curve over `from..to`, `points` values.
    pub fn curve(&self, from: f64, to: f64, points: usize) -> (Vec<f64>, Vec<f64>) {
        let n = points.max(2);
        let xs: Vec<f64> = (0..n).map(|k| from + (to - from) * k as f64 / (n - 1) as f64).collect();
        let ys = xs.iter().map(|&v| self.func.eval(&self.params, v)).collect();
        (xs, ys)
    }
}

/// The state of an open gadget (Integrate or Rise Time).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Integrator {
    pub kind: GadgetKind,
    pub layer: usize,
    pub plot: usize,
    /// The ends of the range, in X data units (in either order).
    pub x0: f64,
    pub x1: f64,
    /// Cluster gadget only: the bottom and top of the rectangle, in Y data units (in either order).
    pub y0: f64,
    pub y1: f64,
    /// Subtract the straight line through the first and last point of the range; for 2D Integrate
    /// (T206), the plane through the region's boundary cells.
    pub end_point_baseline: bool,
    /// 2D Integrate only (T201): the region is the ellipse that fills the rectangle.
    pub circle: bool,
    /// Integrate only (T357): the area of the absolute value of the curve (Origin's Absolute area type)
    /// instead of the signed area.
    pub absolute: bool,
    /// Differentiate and Interpolate (T145): their settings.
    pub di: DiffInterp,
    /// Vertical Cursor only (T144, measured): "Snap Cursor to Nearest X", on by default.
    pub snap: bool,
    /// Differentiate only (T145): Keep Derivative Graph when Close ROI is ticked; closing then keeps the preview as a
    /// graph and its workbook. A setting of the gadget, not an undo step.
    pub keep_graph: bool,
    /// Rise Time only (T788): its settings.
    pub rise: crate::gadget_rise::RiseSettings,
    /// Quick Sigmoidal Fit only (T141): Show Asymptote is off, so the asymptotes are not drawn.
    pub hide_asymptotes: bool,
}

/// One row of the Vertical Cursor's table: the cursor's X in the plot's layer, the plot's Y there and the
/// plot's name (its Y column's short name).
#[derive(Clone, Debug, PartialEq)]
pub struct CursorRow {
    pub layer: usize,
    pub plot: usize,
    pub x: f64,
    pub y: f64,
    pub name: String,
}

/// Anchor points of the Quick Peaks baseline (Origin's "Maximum Anchor Points" default).
pub const QUICK_PEAKS_ANCHORS: usize = 8;

/// The fewest rows the FFT gadget transforms (Origin made a spectrum from 2 and from 3 rows).
pub const FFT_MIN_POINTS: usize = 2;

/// One peak of the Quick Peaks gadget (the columns of its Result sheet).
#[derive(Clone, Debug, PartialEq)]
pub struct QuickPeak {
    /// 1-based row of the plot's data.
    pub row: usize,
    pub x: f64,
    /// The curve's value at the peak.
    pub y: f64,
    /// Height above the baseline.
    pub height: f64,
    /// Area between the curve and the baseline within the peak's limits.
    pub area: f64,
    pub fwhm: f64,
    pub left_x: f64,
    pub right_x: f64,
}

/// What the Quick Peaks gadget found in its range.
#[derive(Clone, Debug, PartialEq)]
pub struct QuickPeaksFound {
    /// 1-based row of the first row inside the range.
    pub first_row: usize,
    pub peaks: Vec<QuickPeak>,
    /// The baseline at each row inside the range.
    pub baseline: Vec<f64>,
}

/// The long name of the workbook that collects the Quick Peaks gadget's results (as Origin's `QkPeak`).
pub const QUICK_PEAKS_BOOK: &str = "QkPeak";
/// The sheet of that workbook the results are appended to.
pub const QUICK_PEAKS_SHEET: &str = "Result";
/// The columns of the Quick Peaks Result sheet: the plot, then one row per peak.
pub const QUICK_PEAKS_COLUMNS: [&str; 8] =
    ["Dataset Identifier", "Peak ID", "Peak Row", "Peak X", "Peak Y", "Height", "Peak Area", "FWHM"];

/// Appends the peaks of one plot to the Quick Peaks Result sheet (the workbook is made the first time),
/// numbering them "Peak 1", "Peak 2", ... within each output. Returns the workbook.
pub fn write_quick_peaks(p: &mut Project, plot: &str, peaks: &[QuickPeak]) -> WindowId {
    use argos_core::{ColumnData, Designation};
    let existing = p.workbooks().find(|b| b.long_name == QUICK_PEAKS_BOOK).map(|b| b.id);
    let book = match existing {
        Some(book) => book,
        None => {
            let book = p.add_workbook(QUICK_PEAKS_BOOK);
            if let Some(b) = p.workbook_mut(book)
                && let Some(s) = b.sheets.first_mut()
            {
                s.name = QUICK_PEAKS_SHEET.to_string();
            }
            for (k, name) in QUICK_PEAKS_COLUMNS.iter().enumerate() {
                let data = if k < 2 { ColumnData::text(Vec::new()) } else { ColumnData::numeric(Vec::new()) };
                if let Ok(id) = p.add_column(book, 0, if k == 0 { Designation::X } else { Designation::Y }, data)
                    && let Some(c) = p.column_mut(id)
                {
                    c.long_name = (*name).to_string();
                    if k == 5 {
                        c.comments = "Peak Height from Baseline".to_string();
                    }
                }
            }
            book
        }
    };
    let ids: Vec<argos_core::ColumnId> = p
        .workbook(book)
        .and_then(|b| b.sheets.first())
        .map(|s| s.columns.iter().map(|c| c.id).collect())
        .unwrap_or_default();
    for (n, q) in peaks.iter().enumerate() {
        let numbers = [q.row as f64, q.x, q.y, q.height, q.area, q.fwhm];
        for (k, id) in ids.iter().enumerate() {
            let Some(c) = p.column_mut(*id) else { continue };
            match k {
                0 | 1 => {
                    let mut v = c.text().map(<[String]>::to_vec).unwrap_or_default();
                    v.push(if k == 0 { plot.to_string() } else { format!("Peak {}", n + 1) });
                    c.data = ColumnData::text(v);
                }
                _ => {
                    let mut v = c.numeric().map(<[f64]>::to_vec).unwrap_or_default();
                    v.push(numbers[k - 2]);
                    c.data = ColumnData::numeric(v);
                }
            }
        }
    }
    book
}

/// New Output of the Quick Sigmoidal Fit gadget: two columns after the last column of the plot's own sheet,
/// "SigmoidalFit X1" and "SigmoidalFit Y1" (comment "<function> Fit of <plot>"), the fit curve in 1000 points
/// from one end of the range to the other.
pub fn write_sigmoid_curve(
    p: &mut Project,
    source: argos_core::ColumnId,
    plot: &str,
    fit: &SigmoidFit,
    from: f64,
    to: f64,
) {
    use argos_core::{ColumnData, Designation};
    let Some((book, sheet)) = p.locate(source).and_then(|(b, s, _)| {
        let i = b.sheets.iter().position(|w| std::ptr::eq(w, s))?;
        Some((b.id, i))
    }) else {
        return;
    };
    let (xs, ys) = fit.curve(from, to, 1000);
    for (k, (designation, values)) in [(Designation::X, xs), (Designation::Y, ys)].into_iter().enumerate() {
        if let Ok(id) = p.add_column(book, sheet, designation, ColumnData::numeric(values))
            && let Some(c) = p.column_mut(id)
        {
            c.long_name = format!("SigmoidalFit {}1", if k == 0 { "X" } else { "Y" });
            if k == 1 {
                c.comments = format!("{} Fit of {plot}", fit.function);
            }
        }
    }
}

/// The name a gadget shows for its plot: the Y column's long name, else its short name.
pub fn plot_name(project: &Project, graph: WindowId, layer: usize, plot: usize) -> String {
    project
        .graph(graph)
        .and_then(|g| g.layers.get(layer))
        .and_then(|l| l.plots.get(plot))
        .and_then(|p| project.column(p.y))
        .map(|c| if c.long_name.is_empty() { c.short_name.clone() } else { c.long_name.clone() })
        .unwrap_or_default()
}

/// The workbook and the graph Keep Derivative Graph makes (T145): Origin's names for the preview's window.
pub const DERIVATIVE_BOOK: &str = "wDerivative";
pub const DERIVATIVE_GRAPH: &str = "gDerivative";

/// Keep Derivative Graph (T145): the graph the Differentiate preview showed, kept. The workbook wDerivative, made
/// every time, has one sheet with X, the curve (its column named `name`) and the derivative (named as its order's
/// "Deriv" title), over the rows used. The graph gDerivative has the curve above and the derivative below, on one
/// linked X axis, each with its title as the Y title and no legend. `date` is the format of the source's X when it is a
/// date or a time. None with fewer than two rows (nothing to plot).
pub fn keep_derivative(
    p: &mut Project,
    name: &str,
    order: usize,
    source: &[(f64, f64)],
    derivative: &[(f64, f64)],
    date: Option<argos_core::format::NumberFormat>,
) -> Option<WindowId> {
    use argos_core::panels::{PanelLayout, PanelPage};
    use argos_core::template::Template;
    use argos_core::{ColumnData, Designation};
    if source.len() < 2 || derivative.len() != source.len() {
        return None;
    }
    let book = p.add_workbook(DERIVATIVE_BOOK);
    let xs: Vec<f64> = source.iter().map(|v| v.0).collect();
    let curve: Vec<f64> = source.iter().map(|v| v.1).collect();
    let deriv: Vec<f64> = derivative.iter().map(|v| v.1).collect();
    let x = p.add_column(book, 0, Designation::X, ColumnData::numeric(xs)).ok()?;
    if let (Some(format), Some(c)) = (date, p.column_mut(x)) {
        // A date or time X keeps its format, as the Vertical Cursor report and the Rise Time report do.
        (c.format, c.width) = (format, Some(24));
    }
    let c = p.add_column(book, 0, Designation::Y, ColumnData::numeric(curve)).ok()?;
    let d = p.add_column(book, 0, Designation::Y, ColumnData::numeric(deriv)).ok()?;
    p.column_mut(c)?.long_name = name.to_string();
    p.column_mut(d)?.long_name = deriv_title(order);
    // The groups are dealt bottom up: the derivative is the lower panel, the curve the upper one.
    let layout = PanelLayout { page: PanelPage::Keep, ..PanelLayout::stack(2) };
    let graph = p.plot_panels(Template::Line, &[vec![d], vec![c]], &layout).ok()?;
    let g = p.graph_mut(graph)?;
    g.long_name = DERIVATIVE_GRAPH.to_string();
    for layer in &mut g.layers {
        let is_deriv = layer.plots.first().is_some_and(|pl| pl.y == d);
        layer.y_axis.title = Some(if is_deriv { deriv_title(order) } else { name.to_string() });
        layer.legend.visible = false;
    }
    Some(graph)
}

/// The Y axis title of the Differentiate preview's second layer (measured: "1st Deriv").
pub fn deriv_title(order: usize) -> String {
    let suffix = match order % 100 {
        11..=13 => "th",
        _ => match order % 10 {
            1 => "st",
            2 => "nd",
            3 => "rd",
            _ => "th",
        },
    };
    format!("{order}{suffix} Deriv")
}

/// The floating preview graph of the Differentiate gadget (Origin's gDerivative window, measured): two stacked layers
/// with a shared X axis over the rows used, the curve above and its derivative below, titled "1st Deriv".
fn deriv_preview(ctx: &egui::Context, graph: WindowId, g: &Integrator, x: &[f64], y: &[f64], name: String) {
    let d = g.derivative(x, y);
    let src = g.derivative_source(x, y);
    egui::Window::new("gDerivative")
        .id(egui::Id::new(("deriv_preview", graph.0)))
        .default_size([520.0, 330.0])
        .default_pos([60.0, 80.0])
        .show(ctx, |ui| {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(500.0, 300.0), Sense::hover());
            let painter = ui.painter_at(rect);
            let font = egui::FontId::proportional(10.0);
            let layers = [(&src, name.as_str()), (&d, "")];
            let titles = [name.clone(), deriv_title(g.di.order)];
            let finite = |v: &[(f64, f64)]| -> Vec<(f64, f64)> {
                v.iter().copied().filter(|p| p.0.is_finite() && p.1.is_finite()).collect()
            };
            let all_x: Vec<f64> = finite(&src).iter().map(|p| p.0).collect();
            let (x0, x1) = all_x.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| (a.min(*v), b.max(*v)));
            if x1.partial_cmp(&x0) != Some(std::cmp::Ordering::Greater) {
                painter.text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    "Too few points in the range",
                    egui::FontId::proportional(12.0),
                    Color32::DARK_GRAY,
                );
                return;
            }
            let height = (rect.height() - 40.0) / 2.0;
            for (i, (pts, _)) in layers.iter().enumerate() {
                let ground = Rect::from_min_size(
                    Pos2::new(rect.left() + 50.0, rect.top() + 6.0 + i as f32 * height),
                    egui::vec2(rect.width() - 80.0, height - 4.0),
                );
                painter.rect_stroke(ground, 0.0, Stroke::new(1.0_f32, Color32::BLACK), egui::StrokeKind::Inside);
                let pts = finite(pts);
                let (lo, hi) =
                    pts.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), p| (a.min(p.1), b.max(p.1)));
                let (lo, hi) = if hi > lo { (lo, hi) } else { (lo - 1.0, lo + 1.0) };
                let pad = 0.05 * (hi - lo);
                let (ya, yb) = (lo - pad, hi + pad);
                let px = |xv: f64| ground.left() + ((xv - x0) / (x1 - x0)) as f32 * ground.width();
                let py = |yv: f64| ground.bottom() - ((yv - ya) / (yb - ya)) as f32 * ground.height();
                let line: Vec<Pos2> = pts.iter().map(|p| Pos2::new(px(p.0), py(p.1))).collect();
                painter.add(egui::Shape::line(line, Stroke::new(1.0_f32, Color32::BLACK)));
                let ystep = argos_plot::ticks::nice_step((yb - ya) / 4.0);
                let mut t = (ya / ystep).ceil() * ystep;
                while t <= yb {
                    painter.text(
                        Pos2::new(ground.right() + 3.0, py(t)),
                        egui::Align2::LEFT_CENTER,
                        argos_core::format::format_general(t, 4),
                        font.clone(),
                        Color32::BLACK,
                    );
                    t += ystep;
                }
                painter.text(
                    Pos2::new(rect.left() + 8.0, ground.center().y),
                    egui::Align2::LEFT_CENTER,
                    &titles[i],
                    egui::FontId::proportional(11.0),
                    Color32::BLACK,
                );
                if i == 1 {
                    let xstep = argos_plot::ticks::nice_step((x1 - x0) / 6.0);
                    let mut t = (x0 / xstep).ceil() * xstep;
                    while t <= x1 {
                        painter.text(
                            Pos2::new(px(t), ground.bottom() + 2.0),
                            egui::Align2::CENTER_TOP,
                            argos_core::format::format_general(t, 4),
                            font.clone(),
                            Color32::BLACK,
                        );
                        t += xstep;
                    }
                }
            }
        });
}

/// What the gadget asks the app to do.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GadgetOp {
    /// Switch the baseline between zero and the line through the end points.
    ToggleBaseline,
    /// 2D Integrate (T201): the region becomes the rectangle (`false`) or the circle in it (`true`).
    SetRegion(bool),
    /// Write the result into a sheet.
    NewOutput,
    /// Rise Time (T788): the same for every curve of the layer, or of the graph.
    NewOutputLayer,
    NewOutputGraph,
    /// Rise Time (T788): bring the workbook with the results forward.
    GoToReport,
    /// Change Data of every range gadget (Rise Time T788, then T142; Statistics and Quick Fit T143): measure this
    /// plot (its index in the layer) instead.
    ChangeData(usize),
    /// Fix ROI Position of every range gadget (Rise Time T788; T142 for the others): the range stops following the mouse.
    ToggleFixed,
    /// Quick Sigmoidal Fit (T141): Show Asymptote on and off; the red asymptote lines are drawn only when on. A view
    /// setting of the gadget, not an undo step.
    ToggleAsymptote,
    /// Quick Fit only: Change Function to the polynomial of this order (1 Linear to 7 7th Order).
    FitOrder(u8),
    /// Integrate only (T357): open the Preferences window (range, baseline, area type).
    Preferences,
    /// Quick Sigmoidal Fit: Change Function, the 0-based index in [`SIGMOID_FUNCTIONS`].
    SigmoidFunction(usize),
    /// Quick Fit and Quick Sigmoidal Fit (T779): Find X/Y... opens the window for the two tables of the fitted curve.
    FindXY,
    /// Expand to Full Plot(s) Range of the range gadgets (T142): widen the range to take in every row of the plot,
    /// with 4 % of the X extent to spare at each end (in decades on a logarithmic X axis).
    ExpandRange,
    /// Differentiate only (T145): Show 1st Derivative or Show 2nd Derivative.
    DerivOrder(usize),
    /// Differentiate only (T145): Keep Derivative Graph when Close ROI on and off.
    ToggleKeepGraph,
    Close,
}

/// The X and Y values of a plot as drawn (no stack offset), and its rows.
pub fn plot_xy(project: &Project, graph: WindowId, layer: usize, plot: usize) -> Option<(Vec<f64>, Vec<f64>)> {
    let p = project.graph(graph)?.layers.get(layer)?.plots.get(plot)?;
    let y = project.column(p.y)?.numeric()?.to_vec();
    let x = match p.x.and_then(|x| project.column(x)).and_then(|c| c.numeric()) {
        Some(x) => x.to_vec(),
        None => (1..=y.len()).map(|i| i as f64).collect(),
    };
    Some((x, y))
}

/// Whether a gadget can measure the plot: its Y column holds numbers (T142). A plot whose column became text
/// after plotting is not offered by Change Data, as `plot_xy` returns nothing for it.
pub fn plot_has_numbers(project: &Project, graph: WindowId, layer: usize, plot: usize) -> bool {
    let Some(p) = project.graph(graph).and_then(|g| g.layers.get(layer)).and_then(|l| l.plots.get(plot)) else {
        return false;
    };
    project.column(p.y).is_some_and(|c| c.numeric().is_some())
}

/// The X and Y values a gadget measures (T209): of the plot's rows, those inside its row range that
/// pass its worksheet filters and are not masked in X or Y, in order (the rows the analysis tools
/// read, and the points the plot's line joins). The Data Reader keeps [`plot_xy`] and its row numbers.
pub fn gadget_xy(project: &Project, graph: WindowId, layer: usize, plot: usize) -> Option<(Vec<f64>, Vec<f64>)> {
    let samples = gadget_samples(project, graph, layer, plot, false)?;
    Some((samples.x, samples.y))
}

#[derive(Default)]
struct GadgetSamples {
    x: Vec<f64>,
    y: Vec<f64>,
    /// Display-only cumulative offsets, matched to the same retained source rows.
    lift: Option<Vec<f64>>,
    /// The worksheet row (1-based) of each retained point.
    rows: Vec<usize>,
}

fn gadget_samples(
    project: &Project,
    graph: WindowId,
    layer: usize,
    plot: usize,
    cumulative: bool,
) -> Option<GadgetSamples> {
    let p = project.graph(graph)?.layers.get(layer)?.plots.get(plot)?;
    let (x, y) = plot_xy(project, graph, layer, plot)?;
    let filters = project.plot_row_filters(p);
    let (start, end) = argos_core::stack::row_range(p, x.len().min(y.len()));
    // Set As Begin / Set As End of the Y column (T87): the rows outside its data range are not drawn, so not measured.
    let (start, end) = match project.column(p.y).and_then(|c| c.data_range) {
        Some(r) => r.clip(start, end),
        None => (start, end),
    };
    let masked = |id: Option<argos_core::ColumnId>, r: usize| {
        id.and_then(|id| project.column(id)).and_then(|c| c.active_mask()).is_some_and(|m| m.contains(&r))
    };
    let keep: Vec<usize> = (start..end)
        .filter(|&r| filters.iter().all(|f| f.passes(r)) && !masked(Some(p.y), r) && !masked(p.x, r))
        .collect();
    let lift = cumulative
        .then(|| crate::reader::cumulative_add(project, graph, layer, plot))
        .flatten()
        .map(|add| keep.iter().map(|&r| add.get(r).copied().unwrap_or(0.0)).collect());
    Some(GadgetSamples {
        x: keep.iter().map(|&r| x[r]).collect(),
        y: keep.iter().map(|&r| y[r]).collect(),
        lift,
        rows: keep.iter().map(|&r| r + 1).collect(),
    })
}

/// The first unbroken run of rows whose X lies inside the range, 1-based inclusive (the rule of
/// the analysis tools' "X from .. to").
pub fn rows_in(x: &[f64], x0: f64, x1: f64) -> Option<(usize, usize)> {
    let (lo, hi) = (x0.min(x1), x0.max(x1));
    let inside = |v: f64| v >= lo && v <= hi;
    let start = x.iter().position(|v| inside(*v))?;
    let len = x[start..].iter().take_while(|v| inside(**v)).count();
    Some((start + 1, start + len))
}

/// Like [`rows_in`] but a row exactly on an end of the range is left out (measured in Origin: the Statistics
/// gadget counts 9 rows, 6 to 14, for x = 0 to 20 step 1 and the range 5 to 15; the FFT gadget uses no point on an end).
pub fn rows_strictly_in(x: &[f64], x0: f64, x1: f64) -> Option<(usize, usize)> {
    let (lo, hi) = (x0.min(x1), x0.max(x1));
    let inside = |v: f64| v > lo && v < hi;
    let start = x.iter().position(|v| inside(*v))?;
    let len = x[start..].iter().take_while(|v| inside(**v)).count();
    Some((start + 1, start + len))
}

impl Integrator {
    /// Intersect gadget: where the gadget's plot crosses each other visible plot of numbers of its layer,
    /// with X inside the range, sorted by X.
    pub fn crossings(&self, project: &Project, graph: WindowId) -> Vec<argos_calc::curves::Intersection> {
        let Some((ax, ay)) = gadget_xy(project, graph, self.layer, self.plot) else { return Vec::new() };
        let count = project.graph(graph).and_then(|g| g.layers.get(self.layer)).map_or(0, |l| l.plots.len());
        let visible = |i: usize| {
            project
                .graph(graph)
                .and_then(|g| g.layers.get(self.layer))
                .and_then(|l| l.plots.get(i))
                .is_some_and(|p| p.visible)
        };
        let (lo, hi) = (self.x0.min(self.x1), self.x0.max(self.x1));
        let (ylo, yhi) = (self.y0.min(self.y1), self.y0.max(self.y1));
        let mut out: Vec<argos_calc::curves::Intersection> = (0..count)
            .filter(|&i| i != self.plot && visible(i))
            .filter_map(|i| gadget_xy(project, graph, self.layer, i))
            .flat_map(|(bx, by)| argos_calc::curves::intersections(&ax, &ay, &bx, &by, false))
            .filter(|p| p.x >= lo && p.x <= hi && p.y >= ylo && p.y <= yhi)
            .collect();
        out.sort_by(|a, b| a.x.total_cmp(&b.x));
        out
    }

    /// The asymptotes of the Quick Sigmoidal Fit that are drawn (T141): none when Show Asymptote is off, else the
    /// finite values of A1, A2 and Vmax.
    pub fn asymptotes(&self, fit: &SigmoidFit) -> Vec<f64> {
        if self.hide_asymptotes {
            return Vec::new();
        }
        ["A1", "A2", "Vmax"].into_iter().map(|n| fit.value(n)).filter(|v| v.is_finite()).collect()
    }

    /// The sigmoidal function this gadget fits (Quick Sigmoidal Fit): `y0` holds its 1-based index in
    /// [`SIGMOID_FUNCTIONS`], 0 meaning the default, Boltzmann (the rectangle's Y ends are not used by this gadget).
    pub fn sigmoid_function(&self) -> &'static str {
        let k = if self.y0.is_finite() { self.y0 as i64 } else { 0 };
        usize::try_from(k - 1).ok().and_then(|i| SIGMOID_FUNCTIONS.get(i)).copied().unwrap_or(SIGMOID_FUNCTIONS[0])
    }

    /// Quick Sigmoidal Fit gadget: the fit of the chosen function (Boltzmann by default) to the rows inside the
    /// range; `None` with fewer points than parameters plus one (at least five) or when the fit fails.
    pub fn sigmoid(&self, x: &[f64], y: &[f64]) -> Option<SigmoidFit> {
        let (a, b) = rows_in(x, self.x0, self.x1)?;
        let (xs, ys) = (&x[a - 1..b], &y[a - 1..b]);
        if xs.iter().zip(ys).filter(|(u, v)| u.is_finite() && v.is_finite()).count() < 5 {
            return None;
        }
        let function = self.sigmoid_function();
        let func = argos_fit::library::get(function)?;
        let report = argos_fit::nlsf::fit(&func, xs, ys, &Default::default()).ok()?;
        let derived = argos_fit::library::derived_values(function, &report.params);
        let params: Vec<f64> = report.params.iter().map(|p| p.value).collect();
        params.iter().all(|v| v.is_finite()).then(|| SigmoidFit {
            function,
            names: report.params.iter().map(|p| p.name.clone()).collect(),
            errors: report.params.iter().map(|p| p.std_error).collect(),
            params,
            derived,
            reduced_chi_sqr: report.stats.reduced_chi_sqr,
            adj_r_squared: report.stats.adj_r_squared,
            func,
            report,
        })
    }

    /// The curve the Differentiate gadget differentiates: the rows strictly inside the range (the preview's upper
    /// layer and the rows Keep Derivative Graph keeps). Empty with no such row.
    pub fn derivative_source(&self, x: &[f64], y: &[f64]) -> Vec<(f64, f64)> {
        match rows_strictly_in(x, self.x0, self.x1) {
            Some((a, b)) => x[a - 1..b].iter().copied().zip(y[a - 1..b].iter().copied()).collect(),
            None => Vec::new(),
        }
    }

    /// Differentiate gadget (T145, measured): the derivative of the rows strictly inside the range, as (x, dy/dx),
    /// at the settings' order and smoothing. Origin's sheet of `y = x^2` at step 0.5 over 0 to 10 held 1.5 at 0.5, 2x
    /// inside and 18.5 at 9.5: the end rows use one-sided differences because the rows beyond the range are not
    /// looked at.
    pub fn derivative(&self, x: &[f64], y: &[f64]) -> Vec<(f64, f64)> {
        let Some((a, b)) = rows_strictly_in(x, self.x0, self.x1) else { return Vec::new() };
        let (xs, ys) = (&x[a - 1..b], &y[a - 1..b]);
        if xs.len() < 2 {
            return Vec::new();
        }
        let opts = argos_calc::differentiate::DiffOptions {
            order: self.di.order.clamp(1, 9),
            smooth: self.di.smooth,
            poly: self.di.poly,
            npts: self.di.window,
        };
        let d = argos_calc::differentiate::differentiate(xs, ys, &opts);
        xs.iter().copied().zip(d).collect()
    }

    /// Interpolate gadget (T145, measured): the curve through the rows strictly inside the range by the settings'
    /// method, at the settings' number of points evenly from the left end of the range to the right end (the ends
    /// are reached by continuing the end segments: Origin's "Y at Left" of `y = x^2` was 7.7 at 2.8, the line through
    /// the rows 3 and 3.5). Empty with fewer rows than the method needs.
    pub fn interpolated(&self, x: &[f64], y: &[f64]) -> Vec<(f64, f64)> {
        let Some((a, b)) = rows_strictly_in(x, self.x0, self.x1) else { return Vec::new() };
        let pts: Vec<(f64, f64)> = x[a - 1..b]
            .iter()
            .zip(&y[a - 1..b])
            .map(|(u, v)| (*u, *v))
            .filter(|(u, v)| u.is_finite() && v.is_finite())
            .collect();
        let need = if self.di.method == InterpKind::Linear { 2 } else { 3 };
        if pts.len() < need || self.di.npts < 2 {
            return Vec::new();
        }
        let (xs, ys): (Vec<f64>, Vec<f64>) = pts.into_iter().unzip();
        let opts = argos_calc::interp::InterpOptions {
            method: self.di.method.method(),
            boundary: argos_calc::interp::SplineBoundary::Natural,
            ..Default::default()
        };
        let (lo, hi) = (self.x0.min(self.x1), self.x0.max(self.x1));
        let (gx, gy) = argos_calc::interp::interp1xy(&xs, &ys, self.di.npts, Some(lo), Some(hi), &opts);
        gx.into_iter().zip(gy).collect()
    }

    /// Vertical Cursor gadget: the cursor's X (the middle of the band).
    pub fn cursor_x(&self) -> f64 {
        (self.x0 + self.x1) / 2.0
    }

    /// Vertical Cursor gadget (measured 2026-12-11): the nearest X of the gadget's plot to `v` ("Snap Cursor to
    /// Nearest X"); `v` itself when the plot has no numbers.
    pub fn snapped(&self, project: &Project, graph: WindowId, v: f64) -> f64 {
        gadget_xy(project, graph, self.layer, self.plot)
            .and_then(|(x, _)| {
                x.into_iter()
                    .filter(|u| u.is_finite())
                    .min_by(|a, b| (a - v).abs().partial_cmp(&(b - v).abs()).unwrap_or(std::cmp::Ordering::Equal))
            })
            .unwrap_or(v)
    }

    /// Vertical Cursor gadget: the least and greatest X of the gadget's plot; typing an X outside gives
    /// Origin's "Input X value is out of range." (measured).
    pub fn x_extent(&self, project: &Project, graph: WindowId) -> Option<(f64, f64)> {
        let (x, _) = gadget_xy(project, graph, self.layer, self.plot)?;
        let mut f = x.into_iter().filter(|u| u.is_finite());
        let first = f.next()?;
        Some(f.fold((first, first), |(a, b), v| (a.min(v), b.max(v))))
    }

    /// Vertical Cursor gadget (measured 2026-12-11): a row for every visible plot of every layer that spans
    /// the cursor, Y by straight interpolation. The cursor stands at one place on the page; the gadget's
    /// own layer reads it as `cursor_x` (snapped), each other layer at the X under that place on its axis.
    pub fn cursor_rows(&self, project: &Project, graph: WindowId) -> Vec<CursorRow> {
        let Some(g) = project.graph(graph) else { return Vec::new() };
        let geoms = argos_plot::layout_geometry(project, graph).ok().unwrap_or_default();
        let page = geoms.get(self.layer).map(|gm| gm.data_to_page(self.cursor_x(), 0.0).0);
        let mut rows = Vec::new();
        for (k, l) in g.layers.iter().enumerate() {
            let xc = if k == self.layer {
                self.cursor_x()
            } else {
                match (geoms.get(k), page) {
                    (Some(gm), Some(p)) => gm.page_to_data(p, gm.frame.y).0,
                    _ => continue,
                }
            };
            for (i, p) in l.plots.iter().enumerate().filter(|(_, p)| p.visible) {
                if let Some(y) = gadget_xy(project, graph, k, i).and_then(|(x, y)| y_at(&x, &y, xc)) {
                    let name = project.column(p.y).map(|c| c.short_name.clone()).unwrap_or_default();
                    rows.push(CursorRow { layer: k, plot: i, x: xc, y, name });
                }
            }
        }
        rows
    }

    /// Statistics gadget: the Y values inside the range; `None` without any.
    pub fn stats(&self, x: &[f64], y: &[f64]) -> Option<RangeStats> {
        let (_, s) = self.range_stats(x, y)?;
        Some(RangeStats { n: s.n, mean: s.mean, sd: s.sd, min: s.min, max: s.max })
    }

    /// The rows strictly inside the range (1-based, inclusive) and the full statistics of their finite Y values.
    fn range_stats(&self, x: &[f64], y: &[f64]) -> Option<((usize, usize), argos_calc::stats::Stats)> {
        let (a, b) = rows_strictly_in(x, self.x0, self.x1)?;
        let ys: Vec<f64> = y[a - 1..b].iter().copied().filter(|v| v.is_finite()).collect();
        if ys.is_empty() {
            return None;
        }
        Some(((a, b), argos_calc::stats::stats(&ys)))
    }

    /// Statistics gadget, New Output: `label\tvalue` lines for the plot's name, the Input Range Index (the first
    /// and last worksheet row of the range, 1-based), N, Sum, Mean, Median, SD, Minimum and Maximum. The items and
    /// their order are Origin's (measured); the label and value layout is Argos's choice, not measured. The numbers are those on screen: the same rows the plot draws. `None`
    /// without any point in the range.
    pub fn stats_report(&self, project: &Project, graph: WindowId) -> Option<Vec<String>> {
        let s = gadget_samples(project, graph, self.layer, self.plot, false)?;
        let ((a, b), st) = self.range_stats(&s.x, &s.y)?;
        let g = |v: f64| argos_core::format::format_general(v, 6);
        Some(vec![
            format!("Dataset Identifier\t{}", plot_name(project, graph, self.layer, self.plot)),
            format!("Input Range Index\t[{}:{}]", s.rows[a - 1], s.rows[b - 1]),
            format!("N\t{}", st.n),
            format!("Sum\t{}", g(st.sum)),
            format!("Mean\t{}", g(st.mean)),
            format!("Median\t{}", g(st.median)),
            format!("SD\t{}", g(st.sd)),
            format!("Minimum\t{}", g(st.min)),
            format!("Maximum\t{}", g(st.max)),
        ])
    }

    /// The Quick Fit gadget's polynomial order (`y0` holds it, 1 to 7; Linear for 0 or anything else, which is
    /// what a gadget started by Quick Fit has).
    pub fn fit_order(&self) -> u8 {
        let k = if self.y0.is_finite() { self.y0 as i64 } else { 0 };
        u8::try_from(k).ok().filter(|k| (1..=7).contains(k)).unwrap_or(1)
    }

    /// The curve that a Find X/Y table of the Quick Fit or Quick Sigmoidal Fit gadget is made from (T779): the fit the
    /// gadget shows, as a fit saves it, with the range of its points. `None` where the gadget shows no fit (no fit
    /// with enough points, or one the gadget refuses) and for the other gadgets.
    pub fn find_curve(&self, x: &[f64], y: &[f64]) -> Option<(FitModel, SavedCurve, DataRange)> {
        match self.kind {
            GadgetKind::QuickFit => {
                // The gadget refuses the fit where it would print it wrong (a high order far from zero); so does Find X/Y.
                self.quick_fit(x, y)?;
                let pts = points_in(x, y, self.x0, self.x1);
                let range = DataRange::of(pts.iter().copied())?;
                let (xs, ys): (Vec<f64>, Vec<f64>) = pts.into_iter().unzip();
                let order = usize::from(self.fit_order());
                if order == 1 {
                    // The default options of the Fit window's Linear Fit: the same numbers for the same points.
                    let (_, curve) = argos_fit::linear::fit_linear_with_curve(&xs, &ys, &Default::default()).ok()?;
                    Some((FitModel::Linear, SavedCurve::Line { curve, weighted: false }, range))
                } else {
                    let (_, curve) =
                        argos_fit::linear::fit_polynomial_with_curve(&xs, &ys, order, &Default::default()).ok()?;
                    Some((FitModel::Polynomial { order }, SavedCurve::Polynomial(curve), range))
                }
            }
            GadgetKind::Sigmoid => {
                let fit = self.sigmoid(x, y)?;
                let (a, b) = rows_in(x, self.x0, self.x1)?;
                let pts = x[a - 1..b].iter().copied().zip(y[a - 1..b].iter().copied());
                let range = DataRange::of(pts.filter(|(u, v)| u.is_finite() && v.is_finite()))?;
                let fitted = FittedParameters::of(&fit.report, true);
                let model = FitModel::BuiltIn(fit.function.to_string());
                Some((model.clone(), SavedCurve::Function { model, fitted }, range))
            }
            _ => None,
        }
    }

    /// The Quick Fit label: order 1 keeps Origin's three measured items; the higher orders name the function and
    /// list Intercept, B1, B2, ... two to a line. `fit` is the fit (`None` when it was refused) and `used` the
    /// number of points in the range.
    pub fn quick_fit_label(fit: Option<&argos_calc::trend::TrendFit>, used: usize, order: u8) -> String {
        let g = |v: f64| argos_core::format::format_general(v, 6);
        match fit {
            Some(f) if f.kind == argos_calc::trend::TrendKind::Linear => {
                let (c0, c1) = (f.coeffs[0], f.coeffs[1]);
                format!("Intercept = {}, Slope = {}\nX Intercept = {}", g(c0), g(c1), g(-c0 / c1))
            }
            Some(f) => {
                let names =
                    std::iter::once("Intercept".to_string()).chain((1..f.coeffs.len()).map(|k| format!("B{k}")));
                let items: Vec<String> = names.zip(&f.coeffs).map(|(n, c)| format!("{n} = {}", g(*c))).collect();
                let name = ["Linear", "Quadratic", "Cubic"]
                    .get(f.coeffs.len() - 2)
                    .map_or_else(|| format!("{}th Order", f.coeffs.len() - 1), |s| (*s).to_string());
                std::iter::once(format!("Function = {name}"))
                    .chain(items.chunks(2).map(|c| c.join(", ")))
                    .collect::<Vec<_>>()
                    .join("\n")
            }
            None if used > usize::from(order) => "Quick Fit: cannot be fitted accurately in the range".to_string(),
            None => "Quick Fit: too few points in the range".to_string(),
        }
    }

    /// Quick Fit gadget: the least-squares polynomial of the chosen order (a straight line for order 1) through
    /// the points inside the range. `None` with too few points or a repeated X, and for orders 2 to 7 when the X
    /// is so far from zero that the coefficients printed would be wrong (see `TrendFit::prints_right`).
    pub fn quick_fit(&self, x: &[f64], y: &[f64]) -> Option<argos_calc::trend::TrendFit> {
        let (xs, ys): (Vec<f64>, Vec<f64>) = points_in(x, y, self.x0, self.x1).into_iter().unzip();
        let order = self.fit_order();
        let kind = match order {
            1 => argos_calc::trend::TrendKind::Linear,
            n => argos_calc::trend::TrendKind::Polynomial { order: n },
        };
        let fit = argos_calc::trend::fit(kind, &xs, &ys)?;
        // The labels print six significant digits: a higher order is refused when the printed polynomial misses the
        // fitted curve (Argos's choice; not measured in Origin). A straight line never is: its intercept and slope
        // are each right to the digits shown, also for dates or a large Y, and the line is drawn from the fit.
        (order == 1 || fit.prints_right(&xs, &ys, 6)).then_some(fit)
    }

    /// FFT gadget (measured): the frequencies and amplitudes of the rows strictly inside the range (at least two,
    /// with a positive mean X step), the one-sided amplitude spectrum of Analysis > FFT's defaults at
    /// the mean X step.
    pub fn spectrum(&self, x: &[f64], y: &[f64]) -> Option<(Vec<f64>, Vec<f64>)> {
        let (a, b) = rows_strictly_in(x, self.x0, self.x1)?;
        let (xs, ys) = (&x[a - 1..b], &y[a - 1..b]);
        if xs.len() < FFT_MIN_POINTS || ys.iter().any(|v| !v.is_finite()) {
            return None;
        }
        let interval = (xs[xs.len() - 1] - xs[0]).abs() / (xs.len() - 1) as f64;
        if !(interval > 0.0 && interval.is_finite()) {
            return None;
        }
        let r = argos_calc::fft::fft_spectrum(ys, &argos_calc::fft::FftOptions { interval, ..Default::default() });
        Some((r.frequency, r.amplitude))
    }

    /// The peaks of the plot's measured points (see [`Integrator::quick_peaks`]), each with the worksheet row it
    /// is in: the rows the data range, the filters and the masks leave out are not counted (T140, T87).
    pub fn quick_peaks_in_sheet(&self, project: &Project, graph: WindowId) -> Option<Vec<QuickPeak>> {
        let s = gadget_samples(project, graph, self.layer, self.plot, false)?;
        let found = self.quick_peaks(&s.x, &s.y)?;
        Some(found.peaks.into_iter().map(|p| QuickPeak { row: s.rows[p.row - 1], ..p }).collect())
    }

    /// Quick Peaks gadget (T140, measured): Origin's defaults of its Preferences. The baseline is made
    /// by the 2nd derivative method (at most 8 anchor points joined by lines) on the curve within the
    /// range, the peaks are local maxima (5 points) of both directions whose height above the baseline
    /// is at least 20 % of the largest, and every peak is integrated above the baseline.
    pub fn quick_peaks(&self, x: &[f64], y: &[f64]) -> Option<QuickPeaksFound> {
        use argos_calc::peakchain::{ChainBaseline, ChainOptions, FindOptions, LimitMode, analyze_peaks};
        let (a, b) = rows_in(x, self.x0, self.x1)?;
        let (xs, ys) = (&x[a - 1..b], &y[a - 1..b]);
        let anchors = argos_calc::second_derivative_anchors_smoothed(xs, ys, QUICK_PEAKS_ANCHORS, 1);
        let opts = ChainOptions {
            baseline: ChainBaseline::Anchors(
                anchors.into_iter().map(|i| (xs[i], ys[i])).collect(),
                argos_calc::interp::InterpMethod::Linear,
            ),
            find: FindOptions { direction: argos_calc::peaks::PeakDirection::Both, ..FindOptions::default() },
            limits: LimitMode::Baseline,
        };
        let r = analyze_peaks(xs, ys, &opts).ok()?;
        let peaks = r
            .peaks
            .iter()
            .map(|p| QuickPeak {
                row: a + p.index,
                x: p.center,
                y: ys[p.index],
                height: p.height,
                area: p.area,
                fwhm: p.fwhm,
                left_x: p.left_x,
                right_x: p.right_x,
            })
            .collect();
        Some(QuickPeaksFound { first_row: a, peaks, baseline: r.baseline })
    }

    /// The rise or fall time over the range (Rise Time gadget).
    pub fn rise(
        &self,
        x: &[f64],
        y: &[f64],
    ) -> Result<argos_calc::risetime::RiseTime, argos_calc::risetime::RiseError> {
        let (a, b) = rows_in(x, self.x0, self.x1).ok_or(argos_calc::risetime::RiseError::TooFewPoints)?;
        argos_calc::risetime::rise_time(x, y, (a - 1, b - 1), &self.rise.options)
    }

    /// The integration over the range, as the analysis tool computes it.
    pub fn result(&self, x: &[f64], y: &[f64]) -> Option<IntegrateResult> {
        let rows = rows_in(x, self.x0, self.x1)?;
        integrate(
            x,
            y,
            &IntegrateOptions {
                end_point_baseline: self.end_point_baseline,
                rows: Some(rows),
                area_type: if self.absolute { AreaType::Absolute } else { AreaType::Mathematical },
            },
        )
    }

    /// The visible plots of the gadget's layer as (index, name), for the Change Data menus.
    fn visible_plots(&self, project: &Project, graph: WindowId) -> Vec<(usize, String)> {
        let layer = project.graph(graph).and_then(|g| g.layers.get(self.layer));
        layer
            .map(|l| {
                (0..l.plots.len())
                    .filter(|&i| l.plots[i].visible && plot_has_numbers(project, graph, self.layer, i))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default()
            .into_iter()
            .map(|i| (i, plot_name(project, graph, self.layer, i)))
            .collect()
    }

    /// Draws the range, the shaded area and the value, and handles dragging and the menu. Returns
    /// the range's rectangle on the screen.
    /// `geom` is the layout of the gadget's layer, `to_screen` maps page points to the screen,
    /// `placement` maps the source values to their displayed multipliers and offsets.
    #[allow(clippy::too_many_arguments)]
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        project: &Project,
        graph: WindowId,
        geom: &LayerGeometry,
        fit: f32,
        to_screen: &dyn Fn((f64, f64)) -> Pos2,
        placement: argos_core::stack::Place,
        c: &MenuContext,
        actions: &mut Vec<Action>,
    ) -> Option<Rect> {
        // The 2D Integrate gadget (T189) reads the layer's field, not a plot.
        let GadgetSamples { x, y, lift, .. } = if self.kind == GadgetKind::Integrate2d {
            GadgetSamples::default()
        } else {
            gadget_samples(project, graph, self.layer, self.plot, self.kind == GadgetKind::Integrate)?
        };
        if self.kind == GadgetKind::VerticalCursor {
            return self.show_vertical_cursor(ui, project, graph, geom, fit, to_screen, placement, c, actions);
        }
        let f = geom.frame;
        let page_x = |v: f64| geom.data_to_page(placement.x(v), 0.0).0;
        let (sx0, sx1) = (to_screen((page_x(self.x0), f.y)).x, to_screen((page_x(self.x1), f.y)).x);
        let frame_top = to_screen((f.x, f.y)).y;
        let frame_bottom = to_screen((f.x, f.y + f.h)).y;
        // Cluster and 2D Integrate take a rectangle, the others a band over the whole frame height.
        let cluster = matches!(self.kind, GadgetKind::Cluster | GadgetKind::Integrate2d | GadgetKind::Intersect);
        let x_at = placement.x(self.x0);
        let screen_y = |v: f64| to_screen(geom.data_to_page(x_at, placement.y(v))).y;
        let (top, bottom) = if cluster {
            let (a, b) = (screen_y(self.y0), screen_y(self.y1));
            let t = a.min(b).clamp(frame_top, frame_bottom);
            (t, a.max(b).clamp(t, frame_bottom))
        } else {
            (frame_top, frame_bottom)
        };
        let range = Rect::from_x_y_ranges(sx0.min(sx1)..=sx0.max(sx1), top..=bottom);
        let painter = ui.painter().clone();

        // The shaded area, strip by strip (each strip is convex), at most about 2000 strips.
        let integrating = self.kind == GadgetKind::Integrate;
        let result = if integrating { self.result(&x, &y) } else { None };
        let rise = (self.kind == GadgetKind::RiseTime).then(|| self.rise(&x, &y));
        let crossings = if self.kind == GadgetKind::Intersect { self.crossings(project, graph) } else { Vec::new() };
        let quick = if self.kind == GadgetKind::QuickPeaks { self.quick_peaks(&x, &y) } else { None };
        let peaks: Vec<(f64, f64)> =
            quick.as_ref().map(|f| f.peaks.iter().map(|p| (p.x, p.y)).collect()).unwrap_or_default();
        let sigmoid = if self.kind == GadgetKind::Sigmoid { self.sigmoid(&x, &y) } else { None };
        let spectrum = if self.kind == GadgetKind::Fft { self.spectrum(&x, &y) } else { None };
        let stats = if self.kind == GadgetKind::Statistics { self.stats(&x, &y) } else { None };
        let line = if self.kind == GadgetKind::QuickFit { self.quick_fit(&x, &y) } else { None };
        if let Some(f) = &line {
            // Origin draws the fit curve over the rows used (its default range is the input data range): a segment
            // for the line, 201 points along the curve for the higher orders.
            let used = points_in(&x, &y, self.x0, self.x1);
            let lo = used.iter().map(|p| p.0).fold(f64::INFINITY, f64::min);
            let hi = used.iter().map(|p| p.0).fold(f64::NEG_INFINITY, f64::max);
            let steps = if f.kind == argos_calc::trend::TrendKind::Linear { 1 } else { 200 };
            let pts: Vec<egui::Pos2> = (0..=steps)
                .map(|k| lo + (hi - lo) * f64::from(k) / f64::from(steps))
                .map(|xv| (xv, f.eval(xv)))
                .filter(|(_, yv)| yv.is_finite())
                .map(|(xv, yv)| to_screen(geom.data_to_page(placement.x(xv), placement.y(yv))))
                .collect();
            painter.add(egui::Shape::line(pts, Stroke::new(1.0_f32, Color32::from_rgb(0, 0, 255))));
        }
        // Origin's Statistics gadget draws the mean across the range in blue, labelled "Mean" and its value
        // at the right end.
        if let Some(st) = &stats {
            let ym = to_screen(geom.data_to_page(placement.x(self.x0), placement.y(st.mean))).y;
            if ym >= range.top() && ym <= range.bottom() {
                painter.line_segment(
                    [Pos2::new(range.left(), ym), Pos2::new(range.right(), ym)],
                    Stroke::new(1.0_f32, Color32::from_rgb(0, 0, 255)),
                );
                painter.text(
                    Pos2::new(range.right() - 1.0, ym),
                    egui::Align2::RIGHT_CENTER,
                    format!(
                        "Mean
{}",
                        argos_core::format::format_general(st.mean, 6)
                    ),
                    egui::FontId::proportional(12.0),
                    Color32::BLACK,
                );
            }
        }
        // The FFT gadget's spectrum is shown in a preview window, as Origin's FFTPREVIEW graph.
        if self.kind == GadgetKind::Fft {
            fft_preview(ui.ctx(), graph, spectrum.as_ref());
        }
        if let Some(s) = &sigmoid {
            // Origin: the asymptotes (A1 and A2) as red lines across the range, and the fit curve in blue over
            // the range (1000 points; here 200 steps).
            let at = |xv: f64, yv: f64| to_screen(geom.data_to_page(placement.x(xv), placement.y(yv)));
            let (lo, hi) = (self.x0.min(self.x1), self.x0.max(self.x1));
            for level in self.asymptotes(s) {
                painter.add(egui::Shape::line_segment(
                    [at(lo, level), at(hi, level)],
                    Stroke::new(1.0_f32, Color32::from_rgb(255, 0, 0)),
                ));
            }
            let (cx, cy) = s.curve(lo, hi, 201);
            let pts: Vec<Pos2> =
                cx.iter().zip(&cy).filter(|(_, v)| v.is_finite()).map(|(xv, yv)| at(*xv, *yv)).collect();
            painter.add(egui::Shape::line(pts, Stroke::new(1.0_f32, Color32::from_rgb(0, 0, 255))));
        }
        if let Some(found) = &quick {
            // Origin's Quick Peaks: each peak's area above the baseline in grey, the baseline in red.
            let at = |xv: f64, yv: f64| to_screen(geom.data_to_page(placement.x(xv), placement.y(yv)));
            let rows = found.first_row - 1..found.first_row - 1 + found.baseline.len();
            let (rx, ry) = (&x[rows.clone()], &y[rows]);
            for q in &found.peaks {
                let strip: Vec<usize> = (0..rx.len()).filter(|&i| rx[i] >= q.left_x && rx[i] <= q.right_x).collect();
                for w in strip.windows(2) {
                    let (i, j) = (w[0], w[1]);
                    painter.add(egui::Shape::convex_polygon(
                        vec![
                            at(rx[i], ry[i]),
                            at(rx[j], ry[j]),
                            at(rx[j], found.baseline[j]),
                            at(rx[i], found.baseline[i]),
                        ],
                        Color32::from_gray(190),
                        Stroke::NONE,
                    ));
                }
            }
            let line: Vec<Pos2> = rx.iter().zip(&found.baseline).map(|(&xv, &bv)| at(xv, bv)).collect();
            painter.add(egui::Shape::line(line, Stroke::new(1.0_f32, Color32::from_rgb(230, 20, 20))));
        }
        for &(px, py) in &peaks {
            let at = to_screen(geom.data_to_page(placement.x(px), placement.y(py)));
            let tip = at + egui::vec2(0.0, -4.0);
            let red = Color32::from_rgb(230, 20, 20);
            painter.line_segment([tip, tip + egui::vec2(0.0, -8.0)], Stroke::new(1.0_f32, red));
            painter.text(
                tip + egui::vec2(0.0, -9.0),
                egui::Align2::CENTER_BOTTOM,
                argos_core::format::format_general(px, 4),
                egui::FontId::proportional(9.0),
                Color32::from_rgb(120, 20, 20),
            );
        }
        for p in &crossings {
            let at = to_screen(geom.data_to_page(placement.x(p.x), placement.y(p.y)));
            painter.circle_stroke(at, 4.0, Stroke::new(1.5_f32, Color32::from_rgb(200, 30, 30)));
            let g = |v: f64| argos_core::format::format_general(v, 4);
            painter.text(
                at + egui::vec2(6.0, -6.0),
                egui::Align2::LEFT_BOTTOM,
                format!("({}, {})", g(p.x), g(p.y)),
                egui::FontId::proportional(10.0),
                Color32::from_rgb(120, 20, 20),
            );
        }
        if let Some(Ok(r)) = &rise {
            let at = |xv: f64, yv: f64| to_screen(geom.data_to_page(placement.x(xv), placement.y(yv)));
            let frame = Rect::from_two_pos(to_screen((f.x, f.y)), to_screen((f.x + f.w, f.y + f.h)));
            crate::gadget_rise::draw(&painter, range, frame, &self.rise, r, &at);
        }
        if let (Some(r), Some((a, b))) = (&result, rows_in(&x, self.x0, self.x1)) {
            let (a, b) = (a - 1, b - 1);
            let base = |i: usize| -> f64 {
                if !self.end_point_baseline || r.x2 == r.x1 {
                    return 0.0;
                }
                let (ya, yb) = (y[a], y[b]);
                ya + (yb - ya) * (x[i] - x[a]) / (x[b] - x[a])
            };
            let step = (b - a).div_ceil(2000).max(1);
            let fill = Color32::from_rgba_unmultiplied(120, 120, 255, 90);
            let shift = |i: usize| lift.as_ref().map_or(0.0, |add| add[i]);
            let pt = |xv: f64, yv: f64, add: f64| to_screen(geom.data_to_page(placement.x(xv), placement.y(yv + add)));
            let mut i = a;
            while i < b {
                let j = (i + step).min(b);
                let (si, sj) = (shift(i), shift(j));
                let ok = [x[i], x[j], y[i], y[j], si, sj].iter().all(|v| v.is_finite());
                if ok {
                    let quad =
                        vec![pt(x[i], base(i), si), pt(x[i], y[i], si), pt(x[j], y[j], sj), pt(x[j], base(j), sj)];
                    // A strip whose curve crosses the baseline is drawn as two triangles.
                    let (da, db) = (y[i] - base(i), y[j] - base(j));
                    if da * db < 0.0 {
                        let t = da / (da - db);
                        let xc = x[i] + t * (x[j] - x[i]);
                        let yc = base(i) + t * (base(j) - base(i));
                        let c = pt(xc, yc, si + t * (sj - si));
                        painter.add(egui::Shape::convex_polygon(vec![quad[0], quad[1], c], fill, Stroke::NONE));
                        painter.add(egui::Shape::convex_polygon(vec![c, quad[2], quad[3]], fill, Stroke::NONE));
                    } else {
                        painter.add(egui::Shape::convex_polygon(quad, fill, Stroke::NONE));
                    }
                }
                i = j;
            }
            if self.end_point_baseline {
                let stroke = Stroke::new(1.0_f32, Color32::from_rgb(60, 60, 200));
                if lift.is_some() {
                    // A straight source baseline bends with the row-dependent cumulative shift.
                    let points = (a..b)
                        .step_by(step)
                        .chain(std::iter::once(b))
                        .map(|i| pt(x[i], base(i), shift(i)))
                        .filter(|p| p.is_finite())
                        .collect();
                    painter.add(egui::Shape::line(points, stroke));
                } else {
                    painter.line_segment([pt(x[a], y[a], 0.0), pt(x[b], y[b], 0.0)], stroke);
                }
            }
        }

        // The range itself, with its value at the top.
        painter.rect_filled(range, 0.0, Color32::from_rgba_unmultiplied(255, 230, 0, 40));
        let edge = Stroke::new(1.5_f32, Color32::from_rgb(230, 170, 0));
        painter.line_segment([range.left_top(), range.left_bottom()], edge);
        painter.line_segment([range.right_top(), range.right_bottom()], edge);
        let text = match (self.kind, &result, &rise) {
            (GadgetKind::Integrate, Some(r), _) => format!("Area = {}", argos_core::format::format_general(r.area, 6)),
            (GadgetKind::Integrate, None, _) => "Area: too few points".to_string(),
            (GadgetKind::RiseTime, _, found) => found.as_ref().map(crate::gadget_rise::label).unwrap_or_default(),
            (GadgetKind::Cluster, _, _) => {
                // Origin marks the points of the tab shown (inside, or outside) in the plot's own marker shape and
                // lists their numbers in its own window; the rectangle has no label.
                for h in self.cluster_hits(project, graph, self.absolute, false).iter().flat_map(|p| &p.hits) {
                    let at = to_screen(geom.data_to_page(placement.x(h.x), placement.y(h.y)));
                    painter.rect_stroke(
                        Rect::from_center_size(at, egui::vec2(8.0, 8.0)),
                        0.0,
                        Stroke::new(1.5_f32, Color32::from_rgb(0, 110, 200)),
                        egui::StrokeKind::Outside,
                    );
                }
                String::new()
            }
            // Differentiate (T145, measured): the range shows no label; the derivative is in the preview window.
            (GadgetKind::Differentiate, _, _) => {
                deriv_preview(ui.ctx(), graph, self, &x, &y, plot_name(project, graph, self.layer, self.plot));
                String::new()
            }
            // Interpolate (T145, measured): an orange 0.5 pt line over the range and the curve's value at each
            // end of the range as a two-line label.
            (GadgetKind::Interpolate, _, _) => {
                let curve = self.interpolated(&x, &y);
                let line: Vec<Pos2> = curve
                    .iter()
                    .filter(|p| p.1.is_finite())
                    .map(|&(u, v)| to_screen(geom.data_to_page(placement.x(u), placement.y(v))))
                    .collect();
                painter.add(egui::Shape::line(line, Stroke::new(1.0_f32, Color32::from_rgb(255, 127, 0))));
                match (curve.first(), curve.last()) {
                    (Some(l), Some(r)) => format!(
                        "Y at Left = {}\nY at Right = {}",
                        argos_core::format::format_general(l.1, 5),
                        argos_core::format::format_general(r.1, 5)
                    ),
                    _ => "Interpolate: too few points in the range".to_string(),
                }
            }
            (GadgetKind::Integrate2d, _, _) => {
                let layer = project.graph(graph).and_then(|g| g.layers.get(self.layer));
                let volume = layer.and_then(|l| argos_plot::field_cells(project, l)).and_then(|(cells, area)| {
                    volume_in(
                        &cells,
                        area,
                        (self.x0, self.x1),
                        (self.y0, self.y1),
                        self.circle,
                        self.end_point_baseline,
                    )
                });
                if self.circle {
                    // The circle region (T201): the ellipse inside the rectangle the edges drag.
                    let pts: Vec<Pos2> = (0..64)
                        .map(|k| {
                            let t = std::f32::consts::TAU * k as f32 / 64.0;
                            range.center() + egui::vec2(t.cos() * range.width() / 2.0, t.sin() * range.height() / 2.0)
                        })
                        .collect();
                    painter.add(egui::Shape::closed_line(pts, Stroke::new(1.5_f32, Color32::from_rgb(200, 30, 30))));
                }
                match volume {
                    Some(v) => {
                        let g = |v: f64| argos_core::format::format_general(v, 5);
                        format!(
                            "Volume = {}\nN = {}, Mean = {}, SD = {}\nMin = {}, Max = {}, Sum = {}\nFWHM X = {}, FWHM Y = {}",
                            g(v.volume),
                            v.n,
                            g(v.mean),
                            g(v.sd),
                            g(v.min),
                            g(v.max),
                            g(v.sum),
                            g(v.fwhm_x),
                            g(v.fwhm_y)
                        )
                    }
                    None => "No cells in the region".to_string(),
                }
            }
            (GadgetKind::VerticalCursor, _, _) => {
                format!("x = {}", argos_core::format::format_general(self.cursor_x(), 6))
            }
            // Origin's default quantities: N, Mean and SD, six significant digits (measured).
            (GadgetKind::Statistics, _, _) => match &stats {
                Some(s) => {
                    let g = |v: f64| argos_core::format::format_general(v, 6);
                    format!(
                        "N = {} Mean = {}
SD = {}",
                        s.n,
                        g(s.mean),
                        g(s.sd)
                    )
                }
                None => "No points in the range".to_string(),
            },
            (GadgetKind::QuickFit, _, _) => {
                Self::quick_fit_label(line.as_ref(), points_in(&x, &y, self.x0, self.x1).len(), self.fit_order())
            }
            // Origin's tool name label is off by default, and it shows nothing else.
            (GadgetKind::Fft, _, _) => String::new(),
            (GadgetKind::Sigmoid, _, _) => match &sigmoid {
                Some(s) => s.label_lines().join("\n"),
                None => "Sigmoidal fit failed in the range".to_string(),
            },
            (GadgetKind::QuickPeaks, _, _) => format!("{} peak(s) found", peaks.len()),
            // Origin's tool name label is off by default, and it shows no count.
            (GadgetKind::Intersect, _, _) => String::new(),
        };
        painter.text(
            range.center_top() + egui::vec2(0.0, 3.0),
            egui::Align2::CENTER_TOP,
            text,
            egui::FontId::proportional(12.0),
            Color32::from_rgb(20, 20, 120),
        );

        // Dragging: an edge moves that end, the body moves both.
        let id = ui.id().with(("integrate_gadget", graph.0));
        let grip = 4.0;
        let left_is_x0 = sx0 <= sx1;
        let body = ui.interact(range.shrink2(egui::vec2(grip, 0.0)), id.with("body"), Sense::click_and_drag());
        let left = ui.interact(
            Rect::from_x_y_ranges(range.left() - grip..=range.left() + grip, top..=bottom),
            id.with("left"),
            Sense::drag(),
        );
        let right = ui.interact(
            Rect::from_x_y_ranges(range.right() - grip..=range.right() + grip, top..=bottom),
            id.with("right"),
            Sense::drag(),
        );
        for r in [&left, &right] {
            if r.hovered() || r.dragged() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
            }
        }
        // The data X under a screen x (inverse of `page_x`).
        let to_x = |sx: f32| {
            let page = f64::from((sx - to_screen((0.0, 0.0)).x) / fit);
            placement.source_x(geom.page_to_data(page, f.y).0)
        };
        let clamp = |sx: f32| sx.clamp(to_screen((f.x, f.y)).x, to_screen((f.x + f.w, f.y)).x);
        // Fix ROI Position: Rise Time's menu sets it, and so do the other gadgets whose menu offers it.
        let fixed = self.rise.fixed;
        let moved = |r: &egui::Response| (r.dragged() && !fixed).then(|| r.interact_pointer_pos()).flatten();
        if let Some(p) = moved(&left) {
            let v = to_x(clamp(p.x));
            if left_is_x0 { self.x0 = v } else { self.x1 = v }
        }
        if let Some(p) = moved(&right) {
            let v = to_x(clamp(p.x));
            if left_is_x0 { self.x1 = v } else { self.x0 = v }
        }
        // Cluster: the top and bottom edges move the rectangle's Y ends, and the body moves it up and down too.
        if cluster {
            let to_y = |sy: f32| {
                let page = f64::from((sy - to_screen((0.0, 0.0)).y) / fit);
                placement.source_y(geom.page_to_data(f.x, page).1)
            };
            let clamp_y = |sy: f32| sy.clamp(frame_top, frame_bottom);
            let edge = |y: f32, name: &str| {
                ui.interact(
                    Rect::from_x_y_ranges(range.left()..=range.right(), y - grip..=y + grip),
                    id.with(name),
                    Sense::drag(),
                )
            };
            let (t, b) = (edge(range.top(), "top"), edge(range.bottom(), "bottom"));
            for r in [&t, &b] {
                if r.hovered() || r.dragged() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
                }
            }
            let top_is_y1 = screen_y(self.y1) <= screen_y(self.y0);
            if let Some(p) = moved(&t) {
                let v = to_y(clamp_y(p.y));
                if top_is_y1 { self.y1 = v } else { self.y0 = v }
            }
            if let Some(p) = moved(&b) {
                let v = to_y(clamp_y(p.y));
                if top_is_y1 { self.y0 = v } else { self.y1 = v }
            }
            if body.dragged() {
                let dy = body.drag_delta().y;
                let (tt, bb) = (range.top() + dy, range.bottom() + dy);
                if tt >= frame_top && bb <= frame_bottom {
                    let (a, b) = (to_y(bb), to_y(tt));
                    if top_is_y1 { (self.y0, self.y1) = (a, b) } else { (self.y1, self.y0) = (a, b) }
                }
            }
        }
        if body.dragged() && !fixed {
            let d = body.drag_delta().x;
            let (l, r) = (range.left() + d, range.right() + d);
            if l >= to_screen((f.x, f.y)).x && r <= to_screen((f.x + f.w, f.y)).x {
                let (a, b) = (to_x(l), to_x(r));
                if left_is_x0 { (self.x0, self.x1) = (a, b) } else { (self.x1, self.x0) = (a, b) }
            }
        }
        // Origin's Cluster gadget has no right-click menu unless its Preferences ask for one; it has a window.
        if self.kind == GadgetKind::Cluster {
            crate::gadget_cluster::window(ui.ctx(), graph, self, project, actions);
            return Some(range);
        }
        body.context_menu(|ui| {
            // Change Data lists the visible plots of the layer, for every range gadget (T142).
            let plots = self.visible_plots(project, graph);
            let fixed = self.rise.fixed;
            let menu = match self.kind {
                GadgetKind::Integrate => menus::integrate_gadget_menu(self.end_point_baseline),
                GadgetKind::QuickPeaks => menus::quick_peaks_gadget_menu(&plots, self.plot, fixed),
                GadgetKind::Sigmoid => {
                    menus::sigmoid_gadget_menu(self.sigmoid_function(), &plots, self.plot, fixed, !self.hide_asymptotes)
                }
                GadgetKind::Fft => menus::fft_gadget_menu(&plots, self.plot, fixed),
                GadgetKind::Differentiate => {
                    menus::differentiate_gadget_menu(self.di.order, &plots, self.plot, fixed, self.keep_graph)
                }
                GadgetKind::Interpolate => menus::interpolate_gadget_menu(&plots, self.plot, fixed),
                GadgetKind::RiseTime => {
                    let report = crate::gadget_rise::report_book(project, graph).is_some();
                    menus::rise_time_gadget_menu(&plots, self.plot, fixed, report)
                }
                GadgetKind::Statistics => menus::statistics_gadget_menu(&plots, self.plot, fixed),
                GadgetKind::QuickFit => menus::quick_fit_gadget_menu(&plots, self.plot, self.fit_order(), fixed),
                GadgetKind::Intersect | GadgetKind::VerticalCursor | GadgetKind::Cluster => menus::plain_gadget_menu(),
                GadgetKind::Integrate2d => menus::integrate_2d_gadget_menu(self.circle, self.end_point_baseline),
            };
            menus::show_context(ui, &menu, c, actions)
        });
        Some(range)
    }
}

/// What the Vertical Cursor window remembers between frames (the labels switch, the Status ticks, the X box).
#[derive(Clone, Default)]
struct CursorUi {
    /// (layer, plot) of the rows whose Status tick is off: their label is not drawn.
    off: Vec<(usize, usize)>,
    /// "Hide Label" (the button on Origin's toolbar).
    hide_labels: bool,
    text: String,
    editing: bool,
    error: bool,
}

/// The colour a plot's curve is drawn in (its line colour for line kinds, else its symbol colour).
fn plot_color32(p: &argos_core::Plot) -> Color32 {
    use argos_core::graph::PlotKind;
    let c = match p.kind {
        PlotKind::Line | PlotKind::LineSymbol | PlotKind::Area | PlotKind::StackedArea | PlotKind::Stacked100Area => {
            p.line.color
        }
        _ => p.symbol.color,
    };
    Color32::from_rgb(c.r, c.g, c.b)
}

impl Integrator {
    /// Gadgets > Vertical Cursor (measured 2026-12-11): a thin red line over the layer with a red tag at the top
    /// and one at the bottom holding the X, the Y of every plot printed in the plot's colour beside the line, and
    /// a floating "Vertical Cursor - X Based on LayerN" window with the X box, "Snap Cursor to Nearest X" and the
    /// table X, Y, Name, Graph, Status. Dragging the line moves it (to the nearest X while snapping).
    #[allow(clippy::too_many_arguments)]
    fn show_vertical_cursor(
        &mut self,
        ui: &mut egui::Ui,
        project: &Project,
        graph: WindowId,
        geom: &LayerGeometry,
        fit: f32,
        to_screen: &dyn Fn((f64, f64)) -> Pos2,
        placement: argos_core::stack::Place,
        c: &MenuContext,
        actions: &mut Vec<Action>,
    ) -> Option<Rect> {
        let f = geom.frame;
        let (top, bottom) = (to_screen((f.x, f.y)).y, to_screen((f.x, f.y + f.h)).y);
        let sx = |v: f64| to_screen((geom.data_to_page(placement.x(v), 0.0).0, f.y)).x;
        let to_x = |s: f32| {
            let page = f64::from((s - to_screen((0.0, 0.0)).x) / fit);
            placement.source_x(geom.page_to_data(page, f.y).0)
        };
        let (left_edge, right_edge) = (to_screen((f.x, f.y)).x, to_screen((f.x + f.w, f.y)).x);
        let red = Color32::from_rgb(255, 0, 0);
        let painter = ui.painter().clone();
        let state_id = ui.id().with(("vertical_cursor_ui", graph.0));
        let mut ui_state: CursorUi = ui.ctx().data(|d| d.get_temp(state_id)).unwrap_or_default();

        // Dragging the line (or its tags).
        let xc = sx(self.cursor_x());
        let grab = Rect::from_x_y_ranges(xc - 7.0..=xc + 7.0, top - 22.0..=bottom + 22.0);
        let body = ui.interact(grab, ui.id().with(("vertical_cursor_line", graph.0)), Sense::click_and_drag());
        if body.hovered() || body.dragged() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
        }
        if body.dragged()
            && let Some(p) = body.interact_pointer_pos()
        {
            let v = to_x(p.x.clamp(left_edge, right_edge));
            let v = if self.snap { self.snapped(project, graph, v) } else { v };
            (self.x0, self.x1) = (v, v);
            ui_state.error = false;
        }
        let xc = sx(self.cursor_x());

        // The line and its two tags.
        painter.line_segment([Pos2::new(xc, top), Pos2::new(xc, bottom)], Stroke::new(1.0_f32, red));
        let tag = |tip_y: f32, dir: f32| {
            let p = |dx: f32, dy: f32| Pos2::new(xc + dx, tip_y + dir * dy);
            painter.add(egui::Shape::convex_polygon(
                vec![p(0.0, 0.0), p(-6.0, 8.0), p(-6.0, 20.0), p(6.0, 20.0), p(6.0, 8.0)],
                red,
                Stroke::NONE,
            ));
        };
        tag(top, -1.0);
        tag(bottom, 1.0);
        painter.text(
            Pos2::new(xc, bottom + 14.0),
            egui::Align2::CENTER_CENTER,
            argos_core::format::format_general(self.cursor_x(), 7),
            egui::FontId::proportional(11.0),
            Color32::WHITE,
        );

        // The Y of every plot at the cursor, in the plot's colour, just right of the line.
        let rows = self.cursor_rows(project, graph);
        let geoms = argos_plot::layout_geometry(project, graph).ok().unwrap_or_default();
        if !ui_state.hide_labels {
            for r in rows.iter().filter(|r| !ui_state.off.contains(&(r.layer, r.plot))) {
                let (Some(gm), Some(plot)) =
                    (geoms.get(r.layer), project.graph(graph).and_then(|g| g.layers.get(r.layer)?.plots.get(r.plot)))
                else {
                    continue;
                };
                let pl = argos_plot::stack_places(project, graph, r.layer)
                    .ok()
                    .and_then(|p| p.get(r.plot).copied())
                    .unwrap_or_default();
                let at = to_screen(gm.data_to_page(pl.x(r.x), pl.y(r.y)));
                painter.text(
                    Pos2::new(xc + 2.0, at.y),
                    egui::Align2::LEFT_CENTER,
                    argos_core::format::format_general(r.y, 7),
                    egui::FontId::proportional(13.0),
                    plot_color32(plot),
                );
            }
        }

        // The window.
        let title = format!("Vertical Cursor - X Based on Layer{}", self.layer + 1);
        let gname = project.graph(graph).map(|g| g.name.clone()).unwrap_or_default();
        let has_report = crate::gadget_cursor::report_place(project, graph).is_some();
        let (mut output, mut go_to_report) = (false, false);
        egui::Window::new(title).id(state_id.with("window")).collapsible(true).resizable(false).show(ui.ctx(), |w| {
            w.horizontal(|w| {
                w.label("X =");
                let shown = argos_core::format::format_general(self.cursor_x(), 14);
                if !ui_state.editing {
                    ui_state.text = shown;
                }
                let r = w.add(egui::TextEdit::singleline(&mut ui_state.text).desired_width(140.0));
                ui_state.editing = r.has_focus();
                if r.lost_focus() && w.input(|i| i.key_pressed(egui::Key::Enter)) {
                    match ui_state.text.trim().parse::<f64>() {
                        Ok(v) if self.x_extent(project, graph).is_some_and(|(a, b)| v >= a && v <= b) => {
                            let v = if self.snap { self.snapped(project, graph, v) } else { v };
                            (self.x0, self.x1) = (v, v);
                            ui_state.error = false;
                        }
                        _ => ui_state.error = true,
                    }
                    ui_state.editing = false;
                }
                w.checkbox(&mut ui_state.hide_labels, "Hide Label");
            });
            w.horizontal(|w| {
                output |= w.push_button("Output Report").clicked();
                go_to_report |= w.add_enabled(has_report, push(egui::Button::new("Go to Report Worksheet"))).clicked();
            });
            if ui_state.error {
                w.colored_label(Color32::from_rgb(200, 0, 0), "Input X value is out of range.");
            }
            w.checkbox(&mut self.snap, "Snap Cursor to Nearest X");
            egui::Grid::new(state_id.with("table")).striped(true).show(w, |w| {
                for h in ["X", "Y", "Name", "Graph", "Status"] {
                    w.strong(h);
                }
                w.end_row();
                for r in &rows {
                    w.label(argos_core::format::format_general(r.x, 7));
                    w.label(argos_core::format::format_general(r.y, 7));
                    w.label(&r.name);
                    let star = if r.layer == self.layer && r.plot == self.plot { "*" } else { "" };
                    w.label(format!("{star}{gname}"));
                    let key = (r.layer, r.plot);
                    let mut on = !ui_state.off.contains(&key);
                    if w.checkbox(&mut on, "").changed() {
                        ui_state.off.retain(|k| *k != key);
                        if !on {
                            ui_state.off.push(key);
                        }
                    }
                    w.end_row();
                }
            });
        });
        ui.ctx().data_mut(|d| d.insert_temp(state_id, ui_state));
        if output {
            actions.push(Action::Gadget { graph, op: GadgetOp::NewOutput });
        }
        if go_to_report {
            actions.push(Action::Gadget { graph, op: GadgetOp::GoToReport });
        }
        body.context_menu(|ui| {
            let menu = menus::plain_gadget_menu();
            menus::show_context(ui, &menu, c, actions)
        });
        Some(grab)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rows_are_the_first_run_inside_the_range() {
        let x = [0.0, 1.0, 2.0, 3.0, 2.0, 1.0];
        assert_eq!(rows_in(&x, 0.5, 2.5), Some((2, 3)));
        assert_eq!(rows_in(&x, 2.5, 0.5), Some((2, 3)), "either order");
        assert_eq!(rows_in(&x, 5.0, 6.0), None);
    }

    #[test]
    fn the_area_matches_the_trapezoid_rule_with_and_without_baseline() {
        let x: Vec<f64> = (0..=10).map(f64::from).collect();
        let y: Vec<f64> = x.iter().map(|v| v + 1.0).collect();
        let mut g = Integrator {
            kind: GadgetKind::Integrate,
            layer: 0,
            plot: 0,
            x0: 2.0,
            x1: 4.0,
            y0: 0.0,
            y1: 0.0,
            end_point_baseline: false,
            circle: false,
            absolute: false,
            snap: false,
            keep_graph: false,
            di: DiffInterp::default(),
            rise: Default::default(),
            hide_asymptotes: false,
        };
        assert!((g.result(&x, &y).unwrap().area - 8.0).abs() < 1e-12, "from 2 to 4 under x + 1");
        g.end_point_baseline = true;
        assert!(g.result(&x, &y).unwrap().area.abs() < 1e-12, "a straight line has no area above its chord");
    }

    #[test]
    fn the_2d_volume_sums_the_cells_inside_the_rectangle() {
        // A 3 x 3 grid at 0, 1, 2 with Z = x + y; cells of area 1.
        let cells: Vec<[f64; 3]> =
            (0..3).flat_map(|r| (0..3).map(move |c| [c as f64, r as f64, (c + r) as f64])).collect();
        let all = volume_in(&cells, 1.0, (-1.0, 3.0), (3.0, -1.0), false, false).unwrap();
        assert_eq!((all.n, all.sum, all.volume, all.min, all.max), (9, 18.0, 18.0, 0.0, 4.0));
        assert!((all.mean - 2.0).abs() < 1e-12);
        // The corner X, Y in 1..2: Z = 2, 3, 3, 4 (ends included), cells of area 0.5.
        let corner = volume_in(&cells, 0.5, (1.0, 2.0), (1.0, 2.0), false, false).unwrap();
        assert_eq!((corner.n, corner.sum, corner.volume), (4, 12.0, 6.0));
        assert!((corner.sd - (2.0f64 / 3.0).sqrt()).abs() < 1e-12);
        assert!(volume_in(&cells, 1.0, (5.0, 6.0), (0.0, 1.0), false, false).is_none());
        // T201: the circle in the square -1..3 (radius 2 about (1, 1)) holds all 9 cells, the corners
        // being sqrt(2) away; the circle in 0..2 (radius 1) leaves the four corners out.
        assert_eq!(volume_in(&cells, 1.0, (-1.0, 3.0), (-1.0, 3.0), true, false).unwrap().n, 9);
        let round = volume_in(&cells, 1.0, (0.0, 2.0), (0.0, 2.0), true, false).unwrap();
        assert_eq!((round.n, round.sum), (5, 10.0), "the centre and the four edge middles");
    }

    #[test]
    fn fwhm_is_the_width_at_half_the_peak() {
        // T203: a triangle 0, 2, 4, 2, 0 at 0..4: half is 2, reached at 1 and 3, so 2 wide.
        let tri = [(0.0, 0.0), (1.0, 2.0), (2.0, 4.0), (3.0, 2.0), (4.0, 0.0)];
        assert!((fwhm(&tri, 2.0) - 2.0).abs() < 1e-12);
        // Between cells: half 1.5 between (0, 0) and (1, 2) at 0.75, and (3, 2) and (4, 0) at 3.25.
        assert!((fwhm(&tri, 1.5) - 2.5).abs() < 1e-12);
        // No fall on one side: undefined.
        assert!(fwhm(&[(0.0, 3.0), (1.0, 4.0), (2.0, 0.0)], 2.0).is_nan());
        // On a grid: Z = 4 - |x - 2| - |y - 2| over 0..4: along each axis through (2, 2) the values
        // are 2, 3, 4, 3, 2, never below half (2): undefined; with a lower peak cut it is defined.
        let cells: Vec<[f64; 3]> = (0..5)
            .flat_map(|r| {
                (0..5).map(move |c| [c as f64, r as f64, 4.0 - (c as f64 - 2.0).abs() - (r as f64 - 2.0).abs()])
            })
            .collect();
        let v = volume_in(&cells, 1.0, (0.0, 4.0), (0.0, 4.0), false, false).unwrap();
        assert!(v.fwhm_x.is_nan() && v.fwhm_y.is_nan(), "{v:?}");
        let cone: Vec<[f64; 3]> = cells.iter().map(|p| [p[0], p[1], (p[2] - 2.0).max(0.0)]).collect();
        let v = volume_in(&cone, 1.0, (0.0, 4.0), (0.0, 4.0), false, false).unwrap();
        assert!((v.fwhm_x - 2.0).abs() < 1e-12 && (v.fwhm_y - 2.0).abs() < 1e-12, "{v:?}");
    }

    #[test]
    fn a_base_plane_through_the_boundary_removes_a_tilt() {
        // T206: a peak of 6 at (2, 2) on a tilted floor z = 1 + 0.5 x + 0.25 y over a 5 x 5 grid.
        let floor = |x: f64, y: f64| 1.0 + 0.5 * x + 0.25 * y;
        let cells: Vec<[f64; 3]> = (0..5)
            .flat_map(|r| {
                (0..5).map(move |c| {
                    let (x, y) = (c as f64, r as f64);
                    [x, y, floor(x, y) + if (c, r) == (2, 2) { 6.0 } else { 0.0 }]
                })
            })
            .collect();
        let (a, b, c) = boundary_plane(&cells).unwrap();
        assert!((a - 1.0).abs() < 1e-9 && (b - 0.5).abs() < 1e-9 && (c - 0.25).abs() < 1e-9);
        let flat = volume_in(&cells, 1.0, (0.0, 4.0), (0.0, 4.0), false, true).unwrap();
        assert!((flat.volume - 6.0).abs() < 1e-9, "only the peak is above the plane: {flat:?}");
        let zero = volume_in(&cells, 1.0, (0.0, 4.0), (0.0, 4.0), false, false).unwrap();
        assert!(zero.volume > flat.volume);
        assert_eq!((flat.sum, flat.n), (zero.sum, zero.n), "the statistics stay of Z");
        // Too few cells for a plane: the zero base.
        assert!(boundary_plane(&cells[..2]).is_none());
    }
}
