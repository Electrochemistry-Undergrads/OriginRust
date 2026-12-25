//! Cox regression on large tables (T822): the cost must not grow with the square of the number of rows, and the sums
//! that are carried from one time to the next must be those of the definitions.

use argos_calc::cox::{Cox, Ties, cox_stratified};
use std::sync::mpsc::channel;
use std::time::Duration;

/// Numbers in [0, 1) that look random and are the same in every run.
struct Numbers(u64);

impl Numbers {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// `n` cases with a continuous and a binary covariate that both act, a third of them censored. With `step` above 0 the
/// times are rounded up to it, so that they tie.
fn cases(n: usize, step: f64) -> (Vec<Vec<f64>>, Vec<f64>, Vec<bool>) {
    let mut r = Numbers(822);
    let (mut x, mut t, mut failed) = (Vec::new(), Vec::new(), Vec::new());
    for _ in 0..n {
        let row = vec![r.next() * 2.0 - 1.0, f64::from(u8::from(r.next() < 0.4))];
        let time = -(1.0 - r.next()).ln() * (-0.7 * row[0] - 0.4 * row[1]).exp();
        t.push(if step > 0.0 { (time / step).ceil() * step } else { time });
        x.push(row);
        failed.push(r.next() < 2.0 / 3.0);
    }
    (x, t, failed)
}

/// 100,000 cases with as many times, in one stratum and in 50,000. MEASURED The limit leaves room for a machine many times slower. The fits run beside the test, so that it ends at the limit.
#[test]
fn a_hundred_thousand_cases_are_fitted_in_seconds() {
    let (done, fits) = channel();
    std::thread::spawn(move || {
        let n = 100_000;
        let (x, t, failed) = cases(n, 0.0);
        for strata in [1, n / 2] {
            let of: Vec<usize> = (0..n).map(|i| i % strata).collect();
            done.send(cox_stratified(&x, &t, &failed, &of, 0.95, Ties::Breslow)).ok();
        }
    });
    for strata in [1, 50_000] {
        let fit = fits.recv_timeout(Duration::from_secs(120)).expect("a fit within two minutes").unwrap();
        assert_eq!((fit.n, fit.curves.len(), fit.schoenfeld.len()), (100_000, strata, fit.events));
        // The coefficients the times were made with, to four standard errors.
        for (b, (se, made)) in fit.coefficients.iter().zip(fit.se.iter().zip([0.7, 0.4])) {
            assert!((b - made).abs() < 4.0 * se && *se < 0.02, "{strata} strata: {b} ({se}) for {made}");
        }
    }
}

/// Survival, martingale and Schoenfeld residuals and the Kaplan-Meier estimate worked out from every risk set anew.
#[test]
fn the_sums_carried_through_the_times_are_those_of_the_definitions() {
    let n = 300;
    let (x, t, failed) = cases(n, 0.05);
    let strata: Vec<usize> = (0..n).map(|i| [4, 0, 4, 9][i % 4]).collect();
    let near = |a: f64, b: f64, what: &str| assert!((a - b).abs() < 1e-12, "{what}: {a} vs {b}");
    for ties in [Ties::Breslow, Ties::Efron] {
        let c: Cox = cox_stratified(&x, &t, &failed, &strata, 0.95, ties).unwrap();
        let w: Vec<f64> =
            x.iter().map(|r| (0..2).map(|j| (r[j] - c.means[j]) * c.coefficients[j]).sum::<f64>().exp()).collect();
        let step = |l: usize, d: usize| if ties == Ties::Efron { l as f64 / d as f64 } else { 0.0 };
        // Of the failures of stratum `s` at `at`: their number, and the sums `w` and `w x_j` that the l-th sees.
        let sees = |s: usize, at: f64, l: usize| {
            let d = (0..n).filter(|&i| strata[i] == s && failed[i] && t[i] == at).count();
            let mut sums = [0.0; 3];
            for i in (0..n).filter(|&i| strata[i] == s && t[i] >= at) {
                let part = if failed[i] && t[i] == at { 1.0 - step(l, d) } else { 1.0 };
                for (sum, v) in sums.iter_mut().zip([1.0, x[i][0], x[i][1]]) {
                    *sum += part * w[i] * v;
                }
            }
            (d, sums)
        };
        for (s, (times, survival)) in [0, 4, 9].into_iter().zip(&c.curves) {
            let mut hazard = 0.0;
            let mut next = times.iter().zip(survival).peekable();
            let mut order: Vec<usize> = (0..n).filter(|&i| strata[i] == s).collect();
            order.sort_by(|&a, &b| t[a].total_cmp(&t[b]));
            for i in order {
                if let Some((&at, curve)) = next.next_if(|(at, _)| **at <= t[i]) {
                    hazard += (0..sees(s, at, 0).0).map(|l| 1.0 / sees(s, at, l).1[0]).sum::<f64>();
                    near(*curve, (-hazard).exp(), "survival");
                }
                near(c.martingale[i], f64::from(u8::from(failed[i])) - hazard * w[i], "martingale");
            }
            assert!(next.next().is_none(), "a time without a case");
        }
        assert_eq!(c.schoenfeld.len(), c.events);
        for ((i, residuals), km) in c.schoenfeld.iter().zip(&c.km_before) {
            let d = sees(strata[*i], t[*i], 0).0;
            for (j, residual) in residuals.iter().enumerate() {
                let mean =
                    (0..d).map(|l| sees(strata[*i], t[*i], l).1).map(|s| s[j + 1] / s[0]).sum::<f64>() / d as f64;
                near(*residual, x[*i][j] - mean, "Schoenfeld");
            }
            let mut earlier: Vec<f64> = (0..n).filter(|&k| failed[k] && t[k] < t[*i]).map(|k| t[k]).collect();
            earlier.sort_by(f64::total_cmp);
            earlier.dedup();
            let left = |at: f64| {
                let died = (0..n).filter(|&k| failed[k] && t[k] == at).count() as f64;
                1.0 - died / t.iter().filter(|v| **v >= at).count() as f64
            };
            near(*km, earlier.into_iter().map(left).product(), "Kaplan-Meier");
        }
    }
}
