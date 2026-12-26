//! The two methods of Average/Merge Multiple Curves that do not average over a common X: Merge (all
//! points joined into one curve, Origin's Sort X) and Follow Curve Trace (cyclic curves averaged
//! point by point along their paths). See `docs/spec/analysis-curve-math.md` section 1.

use crate::curves::{AverageMethod, AverageResult, CurveError, auto_average_points, finite_points, mean_sd, min_max};
use crate::trace::{TraceMethod, trace_interp};
use serde::{Deserialize, Serialize};

/// Origin's Sort X of the Merge method.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum MergeSort {
    /// The points stay in the order of the curves and their rows.
    None,
    /// By X from the smallest (Origin's default).
    #[default]
    Ascending,
    Descending,
}

/// Every point of every curve, one curve after the other, sorted by X as asked; points with the same
/// X keep that order. A point with a missing X or Y is left out, as everywhere in the curve tools.
pub fn merge_curves(curves: &[(&[f64], &[f64])], sort: MergeSort) -> Result<(Vec<f64>, Vec<f64>), CurveError> {
    if curves.len() < 2 {
        return Err(CurveError::TooFewCurves);
    }
    let mut all: Vec<(f64, f64)> = curves.iter().flat_map(|(x, y)| finite_points(x, y)).collect();
    // `partial_cmp` so that -0 and 0 are the same X; every X here is finite.
    let by_x = |a: &(f64, f64), b: &(f64, f64)| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal);
    match sort {
        MergeSort::None => {}
        MergeSort::Ascending => all.sort_by(by_x),
        MergeSort::Descending => all.sort_by(|a, b| by_x(b, a)),
    }
    Ok(all.into_iter().unzip())
}

/// Follow Curve Trace: each curve resampled by [`trace_interp`] at the same number of points along its
/// own path, then X and Y averaged point by point. The curves must start at corresponding places and
/// run the same way round (nothing is rotated or reversed). Not measured in Origin.
pub(crate) fn trace_average(
    curves: &[(&[f64], &[f64])],
    raw: &[Vec<(f64, f64)>],
    points: Option<usize>,
    method: AverageMethod,
) -> Result<AverageResult, CurveError> {
    let method = match method {
        AverageMethod::Linear => TraceMethod::Linear,
        AverageMethod::CubicSpline => TraceMethod::CubicSpline,
        AverageMethod::BSpline => TraceMethod::CubicBSpline,
        AverageMethod::Akima => return Err(CurveError::TraceAkima),
    };
    let n = points.unwrap_or_else(|| auto_average_points(&raw.iter().map(Vec::len).collect::<Vec<_>>()).max(2));
    if n < 2 {
        return Err(CurveError::TooFewPoints);
    }
    let need = if method == TraceMethod::CubicBSpline { 4 } else { 2 };
    let traces: Vec<(Vec<f64>, Vec<f64>)> = curves
        .iter()
        .enumerate()
        .map(|(curve, (x, y))| trace_interp(x, y, method, n).ok_or(CurveError::TraceTooShort { curve, need }))
        .collect::<Result<_, _>>()?;
    let mut r = AverageResult { x: vec![], mean: vec![], sd: vec![], n: vec![], min: vec![], max: vec![] };
    for k in 0..n {
        r.x.push(mean_sd(traces.iter().map(|t| t.0[k])).0);
        let ys = traces.iter().map(|t| t.1[k]);
        let (mean, sd, count) = mean_sd(ys.clone());
        let (lo, hi) = min_max(ys);
        r.mean.push(mean);
        r.sd.push(sd);
        r.n.push(count);
        r.min.push(lo);
        r.max.push(hi);
    }
    Ok(r)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::curves::{AverageOptions, CommonX, XRange, average_curves};

    fn close(a: &[f64], b: &[f64], tol: f64) {
        assert_eq!(a.len(), b.len(), "{a:?} vs {b:?}");
        assert!(a.iter().zip(b).all(|(a, b)| (a - b).abs() <= tol), "{a:?} vs {b:?}");
    }

    /// numpy: a stable argsort (kind="stable") of the joined X, with NaN rows removed first.
    #[test]
    fn merge_joins_the_curves_and_sorts_stably() {
        let nan = f64::NAN;
        let a: (&[f64], &[f64]) = (&[3.0, 1.0, nan, 2.0], &[30.0, 10.0, 99.0, 20.0]);
        let b: (&[f64], &[f64]) = (&[2.0, 0.0, 4.0], &[21.0, 1.0, nan]);
        let merged = |sort| merge_curves(&[a, b], sort).unwrap();
        let none = merged(MergeSort::None);
        close(&none.0, &[3.0, 1.0, 2.0, 2.0, 0.0], 0.0);
        close(&none.1, &[30.0, 10.0, 20.0, 21.0, 1.0], 0.0);
        let up = merged(MergeSort::Ascending);
        close(&up.0, &[0.0, 1.0, 2.0, 2.0, 3.0], 0.0);
        close(&up.1, &[1.0, 10.0, 20.0, 21.0, 30.0], 0.0);
        // repeated X keeps the order of the curves in both directions
        let down = merged(MergeSort::Descending);
        close(&down.0, &[3.0, 2.0, 2.0, 1.0, 0.0], 0.0);
        close(&down.1, &[30.0, 20.0, 21.0, 10.0, 1.0], 0.0);
        assert_eq!(merge_curves(&[a], MergeSort::None), Err(CurveError::TooFewCurves));
    }

    fn opts(x: CommonX, range: XRange, method: AverageMethod) -> AverageOptions {
        AverageOptions { x, range, method, ..AverageOptions::default() }
    }

    fn ring(offset: f64, radius: f64) -> (Vec<f64>, Vec<f64>) {
        (0..=40)
            .map(|i| {
                let t = std::f64::consts::TAU * i as f64 / 40.0;
                (radius * t.cos() + offset, radius * t.sin() + offset)
            })
            .unzip()
    }

    /// Two copies of a closed loop, one shifted and scaled up, the other down: their mean is the loop,
    /// both sweeps kept (an average over X would give the flat line in the middle).
    #[test]
    fn follow_curve_trace_averages_loops_point_by_point() {
        let (ax, ay) = ring(0.01, 1.02);
        let (bx, by) = ring(-0.01, 0.98);
        let (wx, wy) = ring(0.0, 1.0);
        let spec = opts(CommonX::Trace(Some(41)), XRange::Full, AverageMethod::Linear);
        let r = average_curves(&[(&ax, &ay), (&bx, &by)], &spec).unwrap();
        close(&r.x, &wx, 2e-3);
        close(&r.mean, &wy, 2e-3);
        assert!(r.n.iter().all(|&n| n == 2));
        // identical curves give trace_interp's own result, for each method
        for (method, trace) in [
            (AverageMethod::Linear, TraceMethod::Linear),
            (AverageMethod::CubicSpline, TraceMethod::CubicSpline),
            (AverageMethod::BSpline, TraceMethod::CubicBSpline),
        ] {
            let spec = opts(CommonX::Trace(None), XRange::Full, method);
            let r = average_curves(&[(&ax, &ay), (&ax, &ay)], &spec).unwrap();
            let (tx, ty) = trace_interp(&ax, &ay, trace, 205).unwrap();
            assert_eq!((r.x, r.mean), (tx, ty));
            assert!(r.sd.iter().all(|&s| s == 0.0));
        }
        let akima = opts(CommonX::Trace(None), XRange::Full, AverageMethod::Akima);
        assert_eq!(average_curves(&[(&ax, &ay), (&bx, &by)], &akima), Err(CurveError::TraceAkima));
        let flat = [1.0; 4];
        let spec = opts(CommonX::Trace(None), XRange::Full, AverageMethod::Linear);
        assert_eq!(
            average_curves(&[(&ax, &ay), (&flat, &flat)], &spec),
            Err(CurveError::TraceTooShort { curve: 1, need: 2 })
        );
        let message = average_curves(&[(&ax, &ay), (&flat, &flat)], &spec).unwrap_err().to_string();
        assert!(message.contains("a flat curve leaves only one"), "{message}");
    }

    /// The case measured in Origin 2016 (T729, analysis-curve-math.md): y = x^2 on 0..5 and 10 - x on
    /// 1..6 over the full range in 13 points. Origin's B-Spline gave 4.875 at 0.5 and 17 at 5.5.
    #[test]
    fn b_spline_gives_the_values_measured_in_origin() {
        let x1: Vec<f64> = (0..6).map(f64::from).collect();
        let y1: Vec<f64> = x1.iter().map(|x| x * x).collect();
        let x2: Vec<f64> = (1..7).map(f64::from).collect();
        let y2: Vec<f64> = x2.iter().map(|x| 10.0 - x).collect();
        let spec = opts(CommonX::Evenly(13), XRange::Full, AverageMethod::BSpline);
        let r = average_curves(&[(&x1, &y1), (&x2, &y2)], &spec).unwrap();
        assert_eq!((r.x[1], r.x[11]), (0.5, 5.5));
        close(&[r.mean[1], r.mean[11]], &[4.875, 17.0], 1e-9);
        let short = [0.0, 1.0, 2.0];
        assert_eq!(average_curves(&[(&x1, &y1), (&short, &short)], &spec), Err(CurveError::BSplineTooShort(1)));
    }

    #[test]
    fn a_custom_range_continues_the_curves_and_the_tolerance_merges_x() {
        let a: (&[f64], &[f64]) = (&[0.0, 1.0, 2.0], &[0.0, 2.0, 4.0]);
        let b: (&[f64], &[f64]) = (&[1.0, 2.0, 3.0], &[1.0, 1.0, 1.0]);
        let custom = |x_min, x_max| AverageOptions {
            x_min,
            x_max,
            ..opts(CommonX::Evenly(5), XRange::Custom, AverageMethod::Linear)
        };
        // numpy.linspace(-1, 3, 5); the lines are 2x and 1
        let r = average_curves(&[a, b], &custom(Some(-1.0), None)).unwrap();
        close(&r.x, &[-1.0, 0.0, 1.0, 2.0, 3.0], 0.0);
        close(&r.mean, &[-0.5, 0.5, 1.5, 2.5, 3.5], 1e-12);
        for bad in [custom(Some(3.0), Some(3.0)), custom(Some(5.0), None), custom(None, Some(f64::NAN))] {
            assert!(matches!(average_curves(&[a, b], &bad), Err(CurveError::BadCustomRange { .. })));
        }
        let c: (&[f64], &[f64]) = (&[0.0, 1.0005], &[0.0, 4.0]);
        let pooled = |tolerance| AverageOptions {
            tolerance,
            ..opts(CommonX::Points, XRange::Intersection, AverageMethod::Linear)
        };
        assert_eq!(average_curves(&[a, c], &pooled(1e-8)).unwrap().x.len(), 4);
        assert_eq!(average_curves(&[a, c], &pooled(1e-3)).unwrap().x.len(), 3);
        // a tolerance of 0 still joins equal X values
        assert_eq!(average_curves(&[a, c], &pooled(0.0)).unwrap().n[0], 2);
        assert!(matches!(average_curves(&[a, c], &pooled(-1.0)), Err(CurveError::BadTolerance(_))));
    }
}
