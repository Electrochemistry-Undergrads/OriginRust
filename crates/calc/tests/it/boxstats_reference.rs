//! The ranges of box charts against numpy and scipy (`tools/boxstats-ref.py`; none of these numbers come from Origin).

#[path = "../fixtures/boxstats.rs"]
mod fixtures;

use argos_calc::boxstats::{Spread, Summary, error_bar, is_extreme, limits, median_notch, summary};
use fixtures::CASES;

fn sorted(v: &[f64]) -> Vec<f64> {
    let mut v = v.to_vec();
    v.sort_by(f64::total_cmp);
    v
}

/// Equal to 1e-12 of the size of the numbers.
fn near(what: &str, got: f64, want: f64, size: f64) {
    assert!((got - want).abs() <= 1e-12 * size.max(want.abs()), "{what}: got {got:?}, the reference is {want:?}");
}

#[test]
fn every_range_matches_the_reference() {
    for c in CASES {
        let v = sorted(c.values);
        let size = v.iter().fold(0.0f64, |a, x| a.max(x.abs()));
        for &(spread, low, high) in c.limits {
            let what = format!("{} {spread:?}", c.name);
            let (a, b) = limits(&v, spread).unwrap_or_else(|| panic!("{what}: no range"));
            near(&what, a, low, size);
            near(&what, b, high, size);
        }
    }
}

#[test]
fn notches_and_the_heights_of_bars_match_the_reference() {
    for c in CASES {
        let v = sorted(c.values);
        let size = v.iter().fold(0.0f64, |a, x| a.max(x.abs()));
        let (a, b) = median_notch(&v).unwrap();
        near(c.name, a, c.notch.0, size);
        near(c.name, b, c.notch.1, size);
        for &(what, want) in c.summaries {
            near(&format!("{} {what:?}", c.name), summary(&v, what).unwrap(), want, 0.0);
        }
    }
}

/// A range that is a distance from the mean in the reference is the same distance from the top of a bar, and the other
/// ranges stay where they are.
#[test]
fn error_bars_stand_on_the_top_of_the_bar() {
    for c in CASES {
        let v = sorted(c.values);
        let size = v.iter().fold(0.0f64, |a, x| a.max(x.abs()));
        for &(spread, low, high) in c.limits {
            let distance =
                matches!(spread, Spread::Sd(_) | Spread::Se(_) | Spread::Constant(_) | Spread::Confidence(_));
            for &(bar, top) in c.summaries {
                let what = format!("{} {spread:?} on {bar:?}", c.name);
                let got = error_bar(&v, spread, bar);
                if !distance && !bar.is_location() {
                    assert_eq!(got, None, "{what}");
                    continue;
                }
                let half = (high - low) / 2.0;
                let (a, b) = got.unwrap_or_else(|| panic!("{what}: no error bar"));
                near(&what, a, if distance { top - half } else { low }, size + top.abs());
                near(&what, b, if distance { top + half } else { high }, size + top.abs());
            }
        }
    }
    assert_eq!(error_bar(&[4.0], Spread::Sd(1.0), Summary::Count), None, "one value has no SD");
    assert_eq!(error_bar(&[-1.0, 2.0], Spread::Sd(1.0), Summary::GeometricMean), None, "no bar");
}

#[test]
fn what_the_data_do_not_have_is_left_out() {
    let one = [4.0];
    for s in [Spread::Sd(1.0), Spread::Se(1.0), Spread::Confidence(95.0), Spread::GeometricSd(1.0)] {
        assert_eq!(limits(&one, s), None, "{s:?} of one value");
    }
    assert_eq!(limits(&one, Spread::Percentiles(25.0)), Some((4.0, 4.0)));
    assert_eq!(limits(&one, Spread::Outlier(1.5)), Some((4.0, 4.0)));
    assert_eq!(median_notch(&one), Some((4.0, 4.0)));
    assert_eq!((limits(&[], Spread::MinMax), median_notch(&[]), summary(&[], Summary::Count)), (None, None, None));
    // logarithms need values above zero
    let v = [-1.0, 0.0, 2.0];
    assert_eq!(limits(&v, Spread::GeometricSd(1.0)), None);
    assert_eq!(limits(&v[1..], Spread::GeometricSe(1.0)), None);
    assert_eq!(summary(&v, Summary::GeometricMean), None);
    assert_eq!(limits(&v, Spread::Confidence(100.0)), None, "an endless interval");
    // equal values have no spread, not rounding noise
    assert_eq!(limits(&[0.1; 7], Spread::Sd(3.0)).map(|(a, b)| b - a), Some(0.0));
}

#[test]
fn extreme_values_are_further_than_three_ranges_from_the_quartiles() {
    let box_ = (10.0, 12.0);
    assert!(!is_extreme(18.0, box_) && is_extreme(18.001, box_));
    assert!(!is_extreme(4.0, box_) && is_extreme(3.999, box_));
}
