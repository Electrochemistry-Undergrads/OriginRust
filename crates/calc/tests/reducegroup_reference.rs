//! Reduce by Group (T801): the numbers printed in the pictures of OriginLab's page of `reducexy`, random uneven data
//! against pandas (`tools/reducegroup-ref.py`), and the edge cases.

use argos_calc::{GroupDivide, GroupMethod, GroupReduceOptions, MergedX, MergedY, reduce_by_group};
use std::f64::consts::PI;

const NAN: f64 = f64::NAN;
const NONE: GroupReduceOptions = GroupReduceOptions {
    method: GroupMethod::EveryN,
    points: None,
    groups: None,
    increment: None,
    divide: GroupDivide::SourceX,
    start: None,
    end: None,
    merged_x: MergedX::Average,
    merged_y: MergedY::Average,
};

struct Case {
    name: &'static str,
    x: &'static [f64],
    y: &'static [f64],
    opts: GroupReduceOptions,
    /// The groups that hold points: the first six X statistics of `MergedX::ALL` and the ten of `MergedY::ALL`.
    members: &'static [([f64; 6], [f64; 10])],
    /// Every X range: its beginning, centre and end, and its group in `members`.
    rows: &'static [([f64; 3], Option<usize>)],
}

include!("fixtures/reducegroup_reference.rs");

fn near(got: f64, want: f64, tol: f64) -> bool {
    got.is_nan() && want.is_nan() || (got - want).abs() <= tol
}

#[test]
fn random_uneven_data_match_pandas() {
    for c in CASES {
        let x_tol = 1e-15 * c.x.iter().fold(0.0_f64, |m, v| if v.is_nan() { m } else { m.max(v.abs()) }) * 4.0;
        let level = c.y.iter().fold(0.0_f64, |m, v| if v.is_nan() { m } else { m.max(v.abs()) });
        for (j, merged_y) in MergedY::ALL.into_iter().enumerate() {
            // Sums collect the rounding of every term; a spread near 1 of numbers near 1e9 is known to about 1e-7.
            let y_tol = match merged_y {
                MergedY::Sum => 1e-14 * level * 10.0,
                _ => 1e-15 * level * 4.0,
            };
            for (i, merged_x) in MergedX::ALL.into_iter().enumerate() {
                let opts = GroupReduceOptions { merged_x, merged_y, ..c.opts };
                let what = format!("{}, {merged_x:?}, {merged_y:?}", c.name);
                let got = reduce_by_group(c.x, c.y, &[], &opts);
                if merged_x.of_range() && c.rows.is_empty() {
                    assert!(got.is_err(), "{what}");
                    continue;
                }
                let got = got.unwrap_or_else(|e| panic!("{what}: {e}"));
                let want: Vec<(f64, f64)> = if merged_x.of_range() {
                    let empty = if c.opts.divide == GroupDivide::SourceX { 0.0 } else { NAN };
                    c.rows.iter().map(|(x, m)| (x[i - 6], m.map_or(empty, |m| c.members[m].1[j]))).collect()
                } else {
                    c.members.iter().map(|(x, y)| (x[i], y[j])).collect()
                };
                assert_eq!(got.x.len(), want.len(), "{what}");
                for (k, (wx, wy)) in want.into_iter().enumerate() {
                    assert!(near(got.x[k], wx, x_tol), "{what}, row {k}: X {} against {wx}", got.x[k]);
                    assert!(near(got.y[k], wy, y_tol), "{what}, row {k}: Y {} against {wy}", got.y[k]);
                }
                if merged_x.of_range() {
                    let n = c.x.iter().zip(c.y).filter(|(a, b)| a.is_finite() && b.is_finite()).count();
                    let counted = opts.group_count(n, least(c), most(c)).unwrap();
                    assert_eq!(counted, Some(got.x.len()), "{what}");
                }
            }
        }
    }
}

fn used(c: &Case) -> impl Iterator<Item = f64> + '_ {
    c.x.iter().zip(c.y).filter(|(a, b)| a.is_finite() && b.is_finite()).map(|(a, _)| *a)
}
fn least(c: &Case) -> f64 {
    used(c).fold(f64::INFINITY, f64::min)
}
fn most(c: &Case) -> f64 {
    used(c).fold(f64::NEG_INFINITY, f64::max)
}

/// The input of the picture Reducexy_divide_example of OriginLab's page: 16 times of one morning, Y = 1 to 16.
fn printed_times() -> Vec<f64> {
    [
        (1, 5, 30),
        (1, 30, 30),
        (1, 59, 30),
        (2, 2, 30),
        (2, 27, 30),
        (2, 36, 30),
        (2, 55, 30),
        (3, 25, 30),
        (3, 53, 30),
        (4, 22, 30),
        (4, 31, 30),
        (4, 40, 30),
        (5, 49, 30),
        (5, 59, 30),
        (6, 1, 30),
        (7, 0, 0),
    ]
    .iter()
    .map(|&(h, m, s)| f64::from(h * 3600 + m * 60 + s) / 86400.0)
    .collect()
}

#[test]
fn the_printed_example_of_both_divide_choices() {
    let hour = 1.0 / 24.0;
    // With and without the day (2022-02-02), as X can be a time or a date-time.
    for day in [0.0, 2_459_612.5, 44_594.0] {
        let x: Vec<f64> = printed_times().iter().map(|t| day + t).collect();
        let y: Vec<f64> = (1..=16).map(f64::from).collect();
        for (divide, want) in [
            (GroupDivide::SourceX, [2.5, 6.0, 8.5, 11.0, 14.0, 16.0, 0.0]),
            (GroupDivide::BinningX, [2.0, 5.5, 8.5, 11.0, 13.5, 15.0, 16.0]),
        ] {
            let opts = GroupReduceOptions {
                method: GroupMethod::Increment,
                increment: Some(hour),
                divide,
                start: Some(day + hour),
                merged_x: MergedX::Begin,
                ..NONE
            };
            let r = reduce_by_group(&x, &y, &[], &opts).unwrap();
            assert_eq!(r.y, want, "{divide:?} on day {day}");
            for (k, v) in r.x.iter().enumerate() {
                assert!((v - day - f64::from(k as u32 + 1) * hour).abs() < 1e-9, "row {k}: {v}");
            }
            assert_eq!(r.empty(), usize::from(divide == GroupDivide::SourceX));
            assert_eq!(opts.group_count(16, x[0], x[15]), Ok(Some(7)));
        }
    }
}

#[test]
fn the_printed_numbers_of_the_groups_example() {
    // The page reduces X = 1 to 239 to 50 groups by the first X of each; the picture shows the first 11.
    let x: Vec<f64> = (1..=239).map(f64::from).collect();
    let opts = GroupReduceOptions { method: GroupMethod::Groups, groups: Some(50), merged_x: MergedX::First, ..NONE };
    let r = reduce_by_group(&x, &x, &[], &opts).unwrap();
    assert_eq!(r.x.len(), 50);
    assert_eq!(r.x[..11], [1.0, 6.0, 11.0, 16.0, 21.0, 25.0, 30.0, 35.0, 40.0, 44.0, 49.0]);
    // The tutorial's window: 1819 points from 0 to 3299.3 with an increment of 3 give 1100 output points.
    let opts = GroupReduceOptions { method: GroupMethod::Increment, increment: Some(3.0), ..NONE };
    assert_eq!(opts.group_count(1819, 0.0, 3299.3), Ok(Some(1100)));
}

#[test]
fn automatic_values() {
    let x: Vec<f64> = (0..23).map(f64::from).collect();
    let r = reduce_by_group(&x, &x, &[], &NONE).unwrap();
    assert_eq!(r.count, [5, 5, 5, 5, 3]);
    assert_eq!(r.x, [2.0, 7.0, 12.0, 17.0, 21.0]);
    let by = |method| GroupReduceOptions { method, ..NONE };
    assert_eq!(reduce_by_group(&x, &x, &[], &by(GroupMethod::Groups)).unwrap().x.len(), 5);
    // The published formula: (22 - 0) / 23 * 5.
    assert!((by(GroupMethod::Increment).increment_used(23, 0.0, 22.0) - 110.0 / 23.0).abs() < 1e-14);
}

#[test]
fn groups_by_reference_values() {
    let x = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0];
    let y = [10.0, 20.0, NAN, 40.0, 50.0, 60.0];
    let keys = [Some(0), Some(1), Some(0), Some(0), None, Some(1)];
    let opts = GroupReduceOptions { method: GroupMethod::Reference, ..NONE };
    let r = reduce_by_group(&x, &y, &keys, &opts).unwrap();
    assert_eq!((r.x, r.y), (vec![2.5, 4.0], vec![25.0, 40.0]));
    assert_eq!(r.first_row, [Some(0), Some(1)]);
    assert_eq!((r.points, r.outside), (5, 1));
    assert!(reduce_by_group(&x, &y, &[None; 6], &opts).is_err());
}

#[test]
fn single_points_ties_and_constants() {
    let one = |merged_y| reduce_by_group(&[2.0], &[-3.0], &[], &GroupReduceOptions { merged_y, ..NONE }).unwrap().y[0];
    assert_eq!(one(MergedY::Average), -3.0);
    assert_eq!(one(MergedY::Rms), 3.0);
    assert!(one(MergedY::Sd).is_nan() && one(MergedY::Se).is_nan());
    // Equal values have a spread of exactly 0 and their own mean, whatever their digits.
    let x = [0.0, 1.0, 2.0, 3.0, 4.0];
    for v in [0.1, PI * 1e9, 1e-300, -1e200] {
        for (merged_y, want) in [(MergedY::Sd, 0.0), (MergedY::Se, 0.0), (MergedY::Average, v), (MergedY::Median, v)] {
            let r = reduce_by_group(&x, &[v; 5], &[], &GroupReduceOptions { merged_y, ..NONE }).unwrap();
            assert_eq!(r.y, [want], "{merged_y:?} of {v}");
        }
    }
    // Of equal extremes the first row counts.
    let y = [5.0, 1.0, 5.0, 1.0, 3.0];
    let at = |merged_x| reduce_by_group(&x, &y, &[], &GroupReduceOptions { merged_x, ..NONE }).unwrap().x;
    assert_eq!((at(MergedX::OfMinY), at(MergedX::OfMaxY)), (vec![1.0], vec![0.0]));
}

#[test]
fn unusable_options_say_why() {
    let x = [1.0, 2.0, 3.0];
    let run = |x: &[f64], o: GroupReduceOptions| reduce_by_group(x, &[1.0, 2.0, 3.0][..x.len()], &[], &o).unwrap_err();
    let inc = |v| GroupReduceOptions { method: GroupMethod::Increment, increment: Some(v), ..NONE };
    assert!(run(&x, GroupReduceOptions { points: Some(0), ..NONE }).contains("N must be"));
    assert!(
        run(&x, GroupReduceOptions { groups: Some(0), method: GroupMethod::Groups, ..NONE }).contains("at least 1")
    );
    assert!(run(&x, GroupReduceOptions { merged_x: MergedX::Center, ..NONE }).contains("needs X ranges"));
    for v in [0.0, -1.0, NAN, f64::INFINITY] {
        assert!(run(&x, inc(v)).contains("above 0"), "{v}");
    }
    assert!(run(&x, inc(1e-300)).contains("too"));
    assert!(run(&x, GroupReduceOptions { merged_x: MergedX::Begin, ..inc(1e-9) }).contains("the most is"));
    let binning = GroupReduceOptions { divide: GroupDivide::BinningX, ..inc(1.0) };
    assert!(run(&x, GroupReduceOptions { start: Some(5.0), end: Some(4.0), ..binning }).contains("above X End"));
    assert!(run(&x, GroupReduceOptions { start: Some(5.0), end: Some(9.0), ..binning }).contains("no point"));
    assert!(run(&[NAN; 3], NONE).contains("no row"));
    // One X for all points: an increment or one group works, several groups or an automatic increment do not.
    let same = [4.0; 3];
    assert_eq!(reduce_by_group(&same, &x, &[], &inc(1.0)).unwrap().y, [2.0]);
    let groups = |m| GroupReduceOptions { method: GroupMethod::Groups, groups: Some(m), ..NONE };
    assert_eq!(reduce_by_group(&same, &x, &[], &groups(1)).unwrap().y, [2.0]);
    assert!(run(&same, groups(2)).contains("the same"));
    assert!(run(&same, GroupReduceOptions { method: GroupMethod::Increment, ..NONE }).contains("no automatic"));
}

#[test]
fn empty_ranges_and_points_outside_are_counted() {
    let (x, y) = ([0.0, 1.0, 9.0, 10.0], [1.0, 3.0, 5.0, 7.0]);
    let inc = GroupReduceOptions { method: GroupMethod::Increment, increment: Some(2.0), ..NONE };
    // X from the points: empty ranges have no row, as the tutorial's picture shows fewer rows than ranges.
    let r = reduce_by_group(&x, &y, &[], &inc).unwrap();
    assert_eq!((r.x.as_slice(), r.y.as_slice(), r.skipped), (&[0.5, 9.0, 10.0][..], &[2.0, 5.0, 7.0][..], 3));
    let source = GroupReduceOptions { merged_x: MergedX::Begin, end: Some(9.0), ..inc };
    let r = reduce_by_group(&x, &y, &[], &source).unwrap();
    assert_eq!((r.x.as_slice(), r.y.as_slice()), (&[0.0, 2.0, 4.0, 6.0, 8.0][..], &[2.0, 0.0, 0.0, 0.0, 5.0][..]));
    assert_eq!((r.empty(), r.outside), (3, 1));
}

#[test]
fn a_range_without_a_width_holds_only_its_own_x() {
    let (x, y) = ([1.0; 3], [1.0, 2.0, 6.0]);
    let at = |v, merged_x| GroupReduceOptions {
        method: GroupMethod::Groups,
        groups: Some(1),
        divide: GroupDivide::BinningX,
        start: Some(v),
        end: Some(v),
        merged_x,
        ..NONE
    };
    for v in [5.0, 0.0] {
        let r = reduce_by_group(&x, &y, &[], &at(v, MergedX::Begin)).unwrap();
        assert!(r.x == [v] && r.y[0].is_nan() && r.outside == 3, "{v}: {r:?}");
        assert!(reduce_by_group(&x, &y, &[], &at(v, MergedX::Average)).unwrap_err().contains("no point"), "{v}");
    }
    let r = reduce_by_group(&x, &y, &[], &at(1.0, MergedX::Begin)).unwrap();
    assert_eq!((r.x, r.y, r.outside), (vec![1.0], vec![3.0], 0));
}

/// Argos's own choice for X that falls (the page shows only rising X): the ranges run upwards from the smallest X.
#[test]
fn falling_x_counts_from_the_smallest_x() {
    let x = [10.0, 9.0, 8.0, 7.0, 6.0, 5.0, 4.5];
    let y = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0];
    let opts = GroupReduceOptions {
        method: GroupMethod::Increment,
        increment: Some(2.0),
        merged_x: MergedX::Begin,
        ..NONE
    };
    let r = reduce_by_group(&x, &y, &[], &opts).unwrap();
    assert_eq!((r.x, r.y), (vec![4.5, 6.5, 8.5], vec![6.0, 3.5, 1.5]));
}
