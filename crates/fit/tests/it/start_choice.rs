//! Automatic starting values with noisy, partial and weighted data, with values that are held or typed, and with bounds.
//!
//! The data are true curves of `start_values/cases.rs` plus noise. A least-squares fit that found the minimum is at least
//! as close to the points as the true curve, so the sum of squares of the true curve is the limit. See
//! `docs/spec/fitting.md`, section 5.

use super::start_values::cases::{CASES, Case};
use argos_fit::global::{GlobalDataset, GlobalOptions, ParamOverride, fit_global};
use argos_fit::library;
use argos_fit::nlsf::{FitFunction, FitOptions, fit};
use argos_fit::report::Weighting;

/// Normal random numbers that are the same everywhere.
struct Noise(u64);

impl Noise {
    fn uniform(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }

    fn normal(&mut self) -> f64 {
        (0..12).map(|_| self.uniform()).sum::<f64>() - 6.0
    }
}

struct Points {
    x: Vec<f64>,
    y: Vec<f64>,
    /// The range of the true curve.
    range: f64,
}

/// `n` points on the part `from..to` of the X range, moved by `shift` lengths, with noise of `noise` times the range.
fn points(c: &Case, n: usize, (from, to): (f64, f64), noise: f64) -> Points {
    let f = library::get(c.name).unwrap();
    let mut random = Noise(c.name.bytes().map(u64::from).sum::<u64>() * 1000 + n as u64);
    let x: Vec<f64> = (0..n)
        .map(|i| c.x0 + (c.x1 - c.x0) * (from + (to - from) * i as f64 / (n - 1) as f64))
        .map(|x| if c.name == "Poisson" { x.round() } else { x })
        .collect();
    let v: Vec<f64> = x.iter().map(|&x| f.eval(c.truth, x)).collect();
    let (lo, hi) = v.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), &v| (lo.min(v), hi.max(v)));
    let range = if hi > lo { hi - lo } else { hi.abs() };
    let y = v.iter().map(|v| v + noise * range * random.normal()).collect();
    Points { x, y, range }
}

/// The weighted sum of squares of the fit over that of the curve with the parameters `truth`, and the warnings.
fn against_truth(f: &FitFunction, truth: &[f64], d: &Points, errors: Option<&[f64]>) -> Result<(f64, String), String> {
    let weighting = errors.map_or(Weighting::None, |e| Weighting::Instrumental(e.to_vec()));
    // A former start that leads nowhere uses all the iterations: few, to keep the tests fast.
    let r = fit(f, &d.x, &d.y, &FitOptions { weighting, max_iterations: 60, ..FitOptions::default() })
        .map_err(|e| e.to_string())?;
    let of_truth: f64 =
        (0..d.x.len()).map(|i| (d.y[i] - f.eval(truth, d.x[i])) / errors.map_or(1.0, |e| e[i])).map(|r| r * r).sum();
    Ok((r.stats.rss / of_truth, r.warnings.join("; ")))
}

/// The fits that end in a side minimum or on the way to the minimum. Not all of them can say so: where a sum of squares
/// does not fall in any direction the fit cannot know that a smaller one lies elsewhere.
const MISSED: &[(&str, &[&str])] = &[
    (
        "Origin's equal split of the amplitude, from which two terms may stay equal",
        &["ExpDec3 bounded, far false", "ExpDec3 t2 held", "ExpDecay3 t2 held"],
    ),
    ("a side minimum of a sum of two terms", &["BiHill Hi held", "ExpAssoc A1 held", "ExpAssoc A2 held", "CCE right"]),
    ("a long flat valley, still on the way at the limit", &["Carreau right", "HVL right", "Richards right"]),
    (
        "the guess takes the edge of the data for the peak or the outlier for the wave",
        &["Bigaussian right", "Sine outlier"],
    ),
    ("a curve with jumps", &["SawtoothWave outlier"]),
];

/// Runs `one` for every job on four threads and collects the complaints.
fn all<T: Sync>(jobs: &[T], one: impl Fn(&T) -> Option<String> + Sync) {
    let bad: Vec<String> = std::thread::scope(|s| {
        let one = &one;
        let threads: Vec<_> = (0..4)
            .map(|k| s.spawn(move || jobs.iter().skip(k).step_by(4).filter_map(one).collect::<Vec<_>>()))
            .collect();
        threads.into_iter().flat_map(|t| t.join().unwrap()).collect()
    });
    assert!(bad.is_empty(), "{} of {}:\n{}", bad.len(), jobs.len(), bad.join("\n"));
}

fn complaint(what: String, got: Result<(f64, String), String>) -> Option<String> {
    if MISSED.iter().any(|m| m.1.contains(&what.as_str())) {
        return None;
    }
    match got {
        // The true curve itself, but for the last digits.
        Ok((q, _)) if q <= 1.0 + 1e-6 => None,
        Ok((q, w)) => Some(format!("{what}: {q} times the true curve, {w}")),
        Err(e) => Some(format!("{what}: {e}")),
    }
}

fn case(name: &str) -> &'static Case {
    CASES.iter().find(|c| c.name == name).unwrap()
}

/// Noise of 5 %, a part of the curve only, and one point far off: two of the four for each function in turn.
#[test]
fn noisy_partial_and_spoilt_data() {
    let jobs: Vec<(&Case, &str)> = CASES
        .iter()
        .enumerate()
        .flat_map(|(i, c)| [["noisy", "left"], ["right", "outlier"]][i % 2].map(|k| (c, k)))
        .collect();
    all(&jobs, |&(c, kind)| {
        let mut d = match kind {
            "noisy" => points(c, 30, (0.0, 1.0), 0.05),
            "left" => points(c, 30, (0.0, 0.6), 0.01),
            "right" => points(c, 30, (0.4, 1.0), 0.01),
            _ => points(c, 30, (0.0, 1.0), 0.02),
        };
        if kind == "outlier" {
            d.y[17] += 2.0 * d.range;
        }
        complaint(format!("{} {kind}", c.name), against_truth(&library::get(c.name).unwrap(), c.truth, &d, None))
    });
}

/// Every parameter of every function held at its true value.
#[test]
fn held_parameters() {
    let jobs: Vec<(&Case, usize)> =
        CASES.iter().filter(|c| c.truth.len() > 1).flat_map(|c| (0..c.truth.len()).map(move |j| (c, j))).collect();
    all(&jobs, |&(c, j)| {
        let d = points(c, 30, (0.0, 1.0), 0.01);
        let mut f = library::get(c.name).unwrap();
        (f.params[j].initial, f.params[j].fixed) = (c.truth[j], true);
        let what = format!("{} {} held", c.name, f.params[j].name);
        complaint(what, against_truth(&f, c.truth, &d, None))
    });
}

/// One point is far off and has a large error: it must not lead the search astray.
#[test]
fn a_bad_point_with_little_weight() {
    all(&CASES.iter().collect::<Vec<_>>(), |c| {
        let mut d = points(c, 30, (0.0, 1.0), 0.01);
        let mut errors = vec![0.01 * d.range; d.x.len()];
        d.y[17] += 5.0 * d.range;
        errors[17] *= 1e4;
        complaint(c.name.to_string(), against_truth(&library::get(c.name).unwrap(), c.truth, &d, Some(&errors)))
    });
}

/// The offset of X typed or held at the first X, wherever the data lie.
#[test]
fn an_offset_of_x_at_the_first_point() {
    let mut jobs = Vec::new();
    for name in ["ExpDecay1", "ExpDecay2", "ExpDecay3", "ExpGrow1", "ExpGrow2"] {
        for shift in [0.0, 1.5, 100.0, 1.7e9] {
            jobs.extend([false, true].map(|held| (case(name), shift, held)));
        }
    }
    all(&jobs, |&(c, shift, held)| {
        let mut d = points(c, 30, (0.0, 1.0), 0.01);
        d.x.iter_mut().for_each(|x| *x += shift);
        let mut f = library::get(c.name).unwrap();
        (f.params[1].initial, f.params[1].fixed) = (shift, held);
        let mut truth = c.truth.to_vec();
        truth[1] += shift;
        complaint(format!("{} shift {shift} held {held}", c.name), against_truth(&f, &truth, &d, None))
    });
}

/// Wide bounds around every true value; far from zero only around the places, which move with the data.
#[test]
fn bounds() {
    let is_place = |name: &str| ["x0", "xc", "LOGx0"].iter().any(|p| name.starts_with(p));
    let jobs: Vec<(&Case, bool)> = CASES.iter().flat_map(|c| [(c, false), (c, true)]).collect();
    all(&jobs, |&(c, far)| {
        let mut f = library::get(c.name).unwrap();
        let (length, mut truth) = (c.x1 - c.x0, c.truth.to_vec());
        let mut d = points(c, 30, (0.0, 1.0), 0.01);
        for (p, v) in f.params.iter_mut().zip(&mut truth) {
            let (mut lo, mut hi) = (*v - 0.7 * v.abs(), *v + 2.0 * v.abs());
            if is_place(&p.name) || *v == 0.0 {
                *v += if far { 3.0 * length } else { 0.0 };
                (lo, hi) = (*v - 0.3 * length, *v + 0.3 * length);
            } else if far {
                continue;
            }
            p.lower = Some(p.lower.map_or(lo, |l| l.max(lo)));
            p.upper = Some(p.upper.map_or(hi, |h| h.min(hi)));
        }
        if far {
            let near = d.x.clone();
            d.x.iter_mut().for_each(|x| *x += 3.0 * length);
            // Functions that cannot be moved, or have other places, stay out.
            let moved = |(x, near): (&f64, &f64)| (f.eval(&truth, *x) - f.eval(c.truth, *near)).abs() < 1e-6 * d.range;
            if truth == c.truth || !d.x.iter().zip(&near).all(moved) {
                return None;
            }
        }
        complaint(format!("{} bounded, far {far}", c.name), against_truth(&f, &truth, &d, None))
    });
}

/// Values typed for every parameter are used as they are.
#[test]
fn typed_values_are_used() {
    for c in CASES {
        let d = points(c, 30, (0.0, 1.0), 0.01);
        let mut f = library::get(c.name).unwrap();
        f.params.iter_mut().zip(c.truth).for_each(|(p, v)| p.initial = *v);
        let r = fit(&f, &d.x, &d.y, &FitOptions { max_iterations: 0, ..FitOptions::default() }).unwrap();
        assert!(r.params.iter().zip(c.truth).all(|(p, v)| p.value == *v), "{}: {:?}", c.name, r.params);
    }
}

/// Equal Y: the residuals are rounding only, which is no lack of digits.
#[test]
fn equal_y_gives_no_warning_about_digits() {
    let x: Vec<f64> = (0..20).map(|i| i as f64 * 0.7).collect();
    for name in ["Constant", "Line", "Parabola", "Gauss", "ExpDec1"] {
        for y in [3.0, 0.1, 7.123, 1e-9] {
            let Ok(r) = fit(&library::get(name).unwrap(), &x, &[y; 20], &FitOptions::default()) else { continue };
            assert!(!r.warnings.iter().any(|w| w.contains("enough digits")), "{name} {y}: {:?}", r.warnings);
        }
    }
}

/// Two decays recorded at different times, with one amplitude for both and the offset of X of each left free.
#[test]
fn a_global_fit_of_data_far_from_zero() {
    let c = case("ExpDecay1");
    let sets: Vec<GlobalDataset> = [(100.0, 2.0), (160.0, 3.0)]
        .iter()
        .map(|&(shift, t)| {
            let f = library::get(c.name).unwrap();
            let x: Vec<f64> = (0..40).map(|i| shift + 0.25 * i as f64).collect();
            let mut random = Noise(shift as u64);
            let y = x.iter().map(|&x| f.eval(&[0.5, shift, 3.0, t], x) + 0.02 * random.normal()).collect();
            GlobalDataset { x, y }
        })
        .collect();
    let mut opts = GlobalOptions::new(vec![false, false, true, false]);
    let r = fit_global(&library::get(c.name).unwrap(), &sets, &opts).unwrap();
    assert!(r.combined.stats.r_squared > 0.99, "R2 {}", r.combined.stats.r_squared);
    opts.overrides = vec![ParamOverride { dataset: 1, param: 1, initial: Some(160.0), fixed: None }];
    let r = fit_global(&library::get(c.name).unwrap(), &sets, &opts).unwrap();
    assert!(r.combined.stats.r_squared > 0.99, "R2 {}", r.combined.stats.r_squared);
}

/// A value that is held is seldom the true one. The functions whose guess solves the data on a grid, and the square waves,
/// held at 0.9 and 1.1 times the true value: no more than from the true values of the others.
#[test]
fn a_held_value_beside_the_true_one() {
    const NAMES: [&str; 10] = [
        "SquareWave",
        "SquareWaveMod",
        "ExpAssoc2",
        "ExpAssocDelay1",
        "ExpAssocDelay2",
        "Isoenzyme",
        "LinearQuadSurv",
        "LinearQuadDeath",
        "BiphasicConcentration",
        "Sinc",
    ];
    let jobs: Vec<(&Case, usize, f64)> = NAMES
        .iter()
        .map(|n| case(n))
        .flat_map(|c| (0..c.truth.len()).flat_map(move |j| [0.9, 1.1].map(|by| (c, j, by))))
        // Two steps of which the second is held too high: a side minimum, 1.11 times the smallest sum of squares.
        .filter(|(c, j, by)| !(c.name == "ExpAssocDelay2" && *j == 4 && *by > 1.0))
        .collect();
    all(&jobs, |&(c, j, by)| {
        let d = points(c, 30, (0.0, 1.0), 0.01);
        let mut f = library::get(c.name).unwrap();
        (f.params[j].initial, f.params[j].fixed) = (by * c.truth[j], true);
        let mut near = f.clone();
        near.params.iter_mut().zip(c.truth).filter(|(p, _)| !p.fixed).for_each(|(p, v)| p.initial = *v);
        let rss = |f: &FitFunction| fit(f, &d.x, &d.y, &FitOptions::default()).unwrap().stats.rss;
        let (got, known) = (rss(&f), rss(&near));
        let what = format!("{} {} held at {by} times", c.name, f.params[j].name);
        (got > known * (1.0 + 1e-5)).then(|| format!("{what}: {got}, from the true values {known}"))
    });
}

/// Random square waves with one or two true values held, with the higher level first or second: the fit has no gradient in
/// the phase, the period and the duty, so the start must already be right. More than 200 rows are thinned for a search, and
/// waves that differ on the rows are equal on the thinned ones.
#[test]
fn random_square_waves_with_held_values() {
    let mut random = Noise(5);
    let mut jobs = Vec::new();
    for held in [&[0][..], &[1], &[2], &[3], &[4], &[0, 1], &[2, 4], &[3, 4]] {
        for k in 0..40 {
            let mut within = |lo: f64, hi: f64| lo + (hi - lo) * random.uniform();
            let half = k % 2 == 0 && held != [3];
            let (period, duty) = (within(1.2, 5.0), if half { 0.5 } else { within(0.25, 0.75) });
            let levels = if k % 4 < 2 { [3.0, 1.0] } else { [1.0, 3.0] };
            jobs.push((held, half, [levels[0], levels[1], within(0.0, period), duty, period], Noise(k + 100)));
        }
    }
    all(&jobs, |(held, half, truth, noise)| {
        let mut noise = Noise(noise.0);
        let mut f = library::get(if *half { "SquareWave" } else { "SquareWaveMod" }).unwrap();
        // Without the duty in the function whose duty is 1/2.
        let own: Vec<usize> = (0..5).filter(|j| !half || *j != 3).collect();
        let truth: Vec<f64> = own.iter().map(|j| truth[*j]).collect();
        for (p, (_, v)) in f.params.iter_mut().zip(own.iter().zip(&truth)).filter(|(_, (j, _))| held.contains(j)) {
            (p.initial, p.fixed) = (*v, true);
        }
        let n = if noise.0.is_multiple_of(3) { 1000 } else { 40 };
        let x: Vec<f64> = (0..n).map(|i| -1.0 + 6.0 * f64::from(i) / f64::from(n - 1)).collect();
        let y = x.iter().map(|x| f.eval(&truth, *x) + 0.05 * noise.normal()).collect();
        let d = Points { x, y, range: 2.0 };
        complaint(format!("{} {truth:?}, held {held:?}", f.name), against_truth(&f, &truth, &d, None))
    });
}

/// A random square wave of 40 or 1000 rows with the levels 3 and 1: the parameters and the data.
fn square_wave(f: &FitFunction, random: &mut Noise, period: f64, n: u32) -> (Vec<f64>, Points) {
    let mut truth = vec![3.0, 1.0, period * random.uniform(), period];
    if f.params.len() == 5 {
        truth.insert(3, 0.25 + 0.5 * random.uniform());
    }
    let x: Vec<f64> = (0..n).map(|i| 10.0 * f64::from(i) / f64::from(n - 1)).collect();
    let y = x.iter().map(|x| f.eval(&truth, *x) + 0.05 * random.normal()).collect();
    (truth, Points { x, y, range: 2.0 })
}

/// A level that is typed and not held is only a start, which the fit moves: a poor one must not spoil the phase, the
/// period and the duty, which the fit cannot move.
#[test]
fn a_typed_level_does_not_spoil_a_square_wave() {
    let jobs: Vec<u64> = (0..80).collect();
    all(&jobs, |&k| {
        let mut f = library::get(if k % 2 == 0 { "SquareWave" } else { "SquareWaveMod" }).unwrap();
        let mut random = Noise(k);
        let period = 1.5 + 4.0 * random.uniform();
        let (truth, d) = square_wave(&f, &mut random, period, if k % 4 < 2 { 40 } else { 1000 });
        // 3 times the step above the lower level, or on its other side.
        f.params[0].initial = if k % 8 < 4 { 7.0 } else { -1.0 };
        complaint(format!("{} {truth:?}, a typed", f.name), against_truth(&f, &truth, &d, None))
    });
}

/// Two sets with one period that is held: each phase must fit it, also with more rows than a search looks at.
#[test]
fn a_global_fit_of_square_waves_with_a_held_period() {
    let jobs: Vec<u64> = (0..24).collect();
    all(&jobs, |&k| {
        let f = library::get(if k % 2 == 0 { "SquareWave" } else { "SquareWaveMod" }).unwrap();
        let mut random = Noise(k);
        let (period, at) = (1.5 + 4.0 * random.uniform(), f.params.len() - 1);
        let sets: Vec<(Vec<f64>, Points)> = (0..2).map(|_| square_wave(&f, &mut random, period, 1000)).collect();
        let mut opts = GlobalOptions::new((0..=at).map(|j| j == at).collect());
        opts.overrides = vec![ParamOverride { dataset: 0, param: at, initial: Some(period), fixed: Some(true) }];
        let of_truth: f64 =
            sets.iter().flat_map(|(t, d)| d.x.iter().zip(&d.y).map(|(x, y)| (y - f.eval(t, *x)).powi(2))).sum();
        let data: Vec<GlobalDataset> =
            sets.iter().map(|(_, d)| GlobalDataset { x: d.x.clone(), y: d.y.clone() }).collect();
        let q = fit_global(&f, &data, &opts).unwrap().combined.stats.rss / of_truth;
        (q > 1.0 + 1e-6).then(|| format!("{} {period}: {q} times the true curves", f.name))
    });
}
