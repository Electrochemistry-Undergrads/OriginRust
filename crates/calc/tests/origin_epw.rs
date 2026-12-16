//! End Points Weighted baseline anchors against Origin 2016 (T328, analysis-tools 11.7): the rows where
//! `ocmath_create_baseline_end_weighted_linear` (End Points 12 % or 25 %, adjacent averaging, smoothing
//! 0.06) put its baseline through the data, probed with `tools/origin-ref/epw/p1..p6.txt`.

use sheaf_calc::end_points_weighted_anchors;

fn data(n: usize, step: f64, f: impl Fn(f64) -> f64) -> Vec<f64> {
    (0..n).map(|i| f(i as f64 * step)).collect()
}

fn quad(x: f64) -> f64 {
    0.2 + 0.01 * x + 0.002 * x * x
}

fn rows(runs: &[(usize, usize)]) -> Vec<usize> {
    runs.iter().flat_map(|&(a, b)| a..=b).collect()
}

#[test]
fn smooth_curves_keep_origins_rows() {
    // p1 S12, p2 CAV and MIR: the rows do not depend on the curve.
    let want = rows(&[(5, 44), (355, 393)]);
    assert_eq!(end_points_weighted_anchors(&data(401, 0.05, quad), 0.12), want);
    assert_eq!(end_points_weighted_anchors(&data(401, 0.05, |x| 1.0 - 0.002 * x * x), 0.12), want);
    assert_eq!(end_points_weighted_anchors(&data(401, 0.05, |x| 0.2 + 0.002 * (20.0 - x).powi(2)), 0.12), want);
    // p2 E25, N1001, N101.
    assert_eq!(end_points_weighted_anchors(&data(401, 0.05, quad), 0.25), rows(&[(12, 93), (306, 386)]));
    assert_eq!(end_points_weighted_anchors(&data(1001, 0.02, quad), 0.12), rows(&[(14, 112), (887, 984)]));
    assert_eq!(end_points_weighted_anchors(&data(101, 0.2, quad), 0.12), rows(&[(1, 12), (89, 97)]));
}

#[test]
fn outliers_and_steps_remove_origins_rows() {
    let spiked = |row: usize, by: f64| {
        let mut y = data(401, 0.05, quad);
        y[row] += by;
        end_points_weighted_anchors(&y, 0.12)
    };
    // p3 M3, p6 G5, G7, p2 DIP and BUMP, p3 L06, R20, p4 SP3 and SP48.
    assert_eq!(spiked(20, 1e-3), rows(&[(5, 44), (355, 393)]));
    assert_eq!(spiked(20, 5e-3), rows(&[(5, 17), (21, 44), (355, 393)]));
    assert_eq!(spiked(20, 7e-3), rows(&[(5, 15), (23, 44), (355, 393)]));
    assert_eq!(spiked(20, -0.05), rows(&[(5, 15), (23, 44), (355, 393)]));
    assert_eq!(spiked(30, 0.05), rows(&[(5, 25), (33, 44), (355, 393)]));
    assert_eq!(spiked(380, 0.05), rows(&[(5, 44), (355, 375), (383, 393)]));
    assert_eq!(spiked(3, 0.05), rows(&[(6, 44), (355, 393)]));
    assert_eq!(spiked(48, 0.05), rows(&[(5, 43), (355, 393)]));
    // p6 STP: a step of 0.05 from x = 1 on; p6 O5: the tolerance follows the range, not the level.
    let step: Vec<f64> = data(401, 0.05, |x| quad(x) + if x >= 1.0 { 0.05 } else { 0.0 });
    assert_eq!(end_points_weighted_anchors(&step, 0.12), rows(&[(5, 15), (22, 44), (355, 393)]));
    let mut offset = data(401, 0.05, |x| 100.0 + quad(x));
    offset[20] += 5e-3;
    assert_eq!(end_points_weighted_anchors(&offset, 0.12), rows(&[(5, 17), (21, 44), (355, 393)]));
}

#[test]
fn a_ripple_keeps_pairs_at_origins_places() {
    // p6 WA1: 0.001 sin(37 x) on the quadratic. Origin keeps 7-8, 24-25, 367-368 and 384-385; Sheaf's
    // start tolerance 0.0011 x range also passes 29-30 and 41-42 (pairs Origin keeps with a larger
    // ripple, p1 W12), so Origin's own tolerance there is a little smaller; nothing else passes.
    let y = data(401, 0.05, |x| quad(x) + 0.001 * (37.0 * x).sin());
    let got = end_points_weighted_anchors(&y, 0.12);
    for row in [7, 8, 24, 25, 367, 368, 384, 385] {
        assert!(got.contains(&row), "{got:?}");
    }
    let w12 = [7, 8, 24, 25, 29, 30, 41, 42, 367, 368, 384, 385, 389, 390];
    assert!(got.iter().all(|r| w12.contains(r)), "{got:?}");
}

#[test]
fn edge_cases_give_sorted_unique_rows() {
    // Half the data at each end: the two ranges overlap, each row comes once and in order.
    for n in [6, 8, 11, 16, 40] {
        let rows = end_points_weighted_anchors(&data(n, 0.05, quad), 0.5);
        assert!(rows.windows(2).all(|w| w[0] < w[1]), "n {n}: {rows:?}");
    }
    // A fraction above one half is taken as one half; huge ones do not overflow.
    assert_eq!(
        end_points_weighted_anchors(&data(40, 0.05, quad), 0.5),
        end_points_weighted_anchors(&data(40, 0.05, quad), 1e300)
    );
    // Flat data: every candidate row lies on the baseline, whatever the level.
    for level in [0.7, 123.456] {
        assert_eq!(end_points_weighted_anchors(&vec![level; 401], 0.12), rows(&[(5, 44), (355, 393)]));
    }
    // A range too small to scale (subnormal) ends at once, with every candidate.
    let tiny: Vec<f64> = (0..401).map(|i| if i % 3 == 0 { 4e-321 } else { 0.0 }).collect();
    assert_eq!(end_points_weighted_anchors(&tiny, 0.12).len(), 79);
    // Few rows or no end stretch: nothing.
    assert!(end_points_weighted_anchors(&[1.0, 2.0], 0.12).is_empty());
    assert!(end_points_weighted_anchors(&data(401, 0.05, quad), 0.0).is_empty());
    assert!(end_points_weighted_anchors(&data(401, 0.05, quad), f64::NAN).is_empty());
}
