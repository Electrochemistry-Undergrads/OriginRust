//! The fit functions of OriginLab's published function reference (T780): values, names, limits and derived parameters.
//!
//! `tests/data/documented_functions.json` is written by `tools/fit-functions-ref.py`, which has each function in the
//! page's own form and evaluates it with mpmath at 60 digits; nothing there comes from Argos's formulas.

use std::collections::BTreeMap;

use argos_fit::Parameter;
use argos_fit::nlsf::FitFunction;
use argos_fit::{library, simulate};
use serde::Deserialize;

#[derive(Deserialize)]
struct Reference {
    category: String,
    params: Vec<String>,
    cases: Vec<Case>,
}

#[derive(Deserialize)]
struct Case {
    values: Vec<f64>,
    x: Vec<f64>,
    y: Vec<f64>,
}

fn reference() -> BTreeMap<String, Reference> {
    serde_json::from_str(include_str!("../data/documented_functions.json")).unwrap()
}

/// Value of a library function.
fn at(name: &str, params: &[f64], x: f64) -> f64 {
    library::get(name).unwrap().eval(params, x)
}

/// The derived parameters of a function at the given parameter values.
fn derived(name: &str, values: &[f64]) -> BTreeMap<String, f64> {
    let f = library::get(name).unwrap();
    let params: Vec<Parameter> = f
        .params
        .iter()
        .zip(values)
        .map(|(p, &value)| Parameter {
            name: p.name.clone(),
            value,
            std_error: 0.0,
            fixed: false,
            t_value: 0.0,
            prob_t: 0.0,
            lcl: 0.0,
            ucl: 0.0,
            dependency: 0.0,
        })
        .collect();
    library::derived_values(name, &params).into_iter().collect()
}

fn close(got: f64, want: f64, rel: f64) -> bool {
    (got - want).abs() <= rel * want.abs()
}

/// Trapezoid sum with `n` steps.
fn area(f: impl Fn(f64) -> f64, from: f64, to: f64, n: usize) -> f64 {
    let h = (to - from) / n as f64;
    (0..=n).map(|i| f(from + h * i as f64) * if i == 0 || i == n { 0.5 * h } else { h }).sum()
}

#[test]
fn values_match_the_independent_reference() {
    let table = reference();
    assert_eq!(table.len(), 107, "101 added functions and 6 that had no usable formula");
    let mut wrong = Vec::new();
    for (name, r) in &table {
        let f = library::get(name).unwrap_or_else(|| panic!("{name} is not in the library"));
        for case in &r.cases {
            let scale = case.y.iter().fold(0.0f64, |m, v| m.max(v.abs()));
            for (&x, &want) in case.x.iter().zip(&case.y) {
                let got = f.eval(&case.values, x);
                // A value near a zero crossing keeps the rounding of its terms.
                if (got - want).abs() > 1e-12 * want.abs() + 1e-14 * scale || !got.is_finite() {
                    wrong.push(format!("{name} {:?} x = {x}: {got:e}, not {want:e}", case.values));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{} values differ:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn names_categories_and_parameter_order_follow_the_pages() {
    let list: BTreeMap<_, _> = library::list().into_iter().map(|e| (e.name.clone(), e)).collect();
    for (name, r) in reference() {
        let e = list.get(name.as_str()).unwrap_or_else(|| panic!("{name} is not listed"));
        assert_eq!(e.category, r.category, "{name}");
        let names = e.params.clone();
        assert_eq!(names, r.params, "{name}");
        let f = library::get(&name).unwrap();
        assert!(!f.equation.is_empty(), "{name} shows its equation");
        assert_eq!(f.params.len(), names.len(), "{name}");
    }
}

/// The formula shown to the user and the code behind it are the same function.
#[test]
fn shown_formulas_agree_with_the_code() {
    for e in library::list() {
        let (Some(text), Some(r)) = (e.formula, reference().remove(&e.name)) else { continue };
        let names: Vec<&str> = r.params.iter().map(String::as_str).collect();
        let model = FitFunction::from_formula(&e.name, &text, &names).unwrap_or_else(|m| panic!("{}: {m}", e.name));
        for case in &r.cases {
            let scale = case.y.iter().fold(0.0f64, |m, v| m.max(v.abs()));
            for (&x, &want) in case.x.iter().zip(&case.y) {
                let got = model.eval(&case.values, x);
                // At x = 0 some of the written formulas divide by zero; the code gives the limit.
                if x == 0.0 && !got.is_finite() {
                    continue;
                }
                assert!((got - want).abs() <= 1e-10 * scale, "{} at {x}: {got}, not {want}", e.name);
            }
        }
    }
}

#[test]
fn peak_functions_have_the_area_they_name() {
    // PearsonIV: A is the area for any skewness.
    for (m, v, alpha) in [(3.0, 0.0, 1.0), (2.5, 1.5, 0.7), (4.0, -6.0, 2.0), (30.0, 40.0, 3.0)] {
        let p = [0.0, 2.5, m, v, alpha, 0.4];
        // x = lam + alpha tan(u) makes the interval finite.
        let f = |u: f64| at("PearsonIV", &p, 0.4 + alpha * u.tan()) * alpha / u.cos().powi(2);
        let end = std::f64::consts::FRAC_PI_2 * (1.0 - 1e-9);
        assert!((area(f, -end, end, 20_000) - 2.5).abs() < 1e-6, "m = {m}, v = {v}: {}", area(f, -end, end, 20_000));
    }
    // m = 1, v = 0 is a Lorentzian.
    let (got, want) = (at("PearsonIV", &[0.0, 1.0, 1.0, 0.0, 2.0, 0.0], 3.0), 2.0 / (std::f64::consts::PI * 13.0));
    assert!(close(got, want, 1e-13), "{got} {want}");
    // A very large m must not overflow the gamma functions.
    assert!(at("PearsonIV", &[0.0, 1.0, 500.0, 300.0, 1.0, 0.0], -0.3).is_finite());
    assert!(at("PearsonIV", &[0.0, 1.0, 0.5, 0.0, 1.0, 0.0], 0.0).is_nan(), "no finite area at m = 1/2");
    // Giddings: the part at x = 0 is missing, 1 - exp(-xc/w).
    for (xc, w) in [(5.0f64, 1.0f64), (2.0, 1.5), (100.0, 0.5)] {
        let a = area(|x| at("Giddings", &[0.0, xc, w, 3.0], x), 0.0, xc + 60.0 * (w + (xc * w).sqrt()), 200_000);
        assert!((a - 3.0 * (1.0 - (-xc / w).exp())).abs() < 1e-5, "xc = {xc}, w = {w}: {a}");
    }
}

#[test]
fn limits_and_edges() {
    // Giddings before the injection and far away, where the Bessel function alone overflows.
    assert_eq!(at("Giddings", &[1.0, 5.0, 1.0, 5.0], -0.1), 1.0);
    let far = at("Giddings", &[0.0, 1000.0, 0.1, 1.0], 1000.0);
    assert!(close(far, 1.0 / (4.0 * std::f64::consts::PI * 100.0f64).sqrt(), 1e-3), "{far}");
    // The two series of the Bessel function meet without a step.
    let around = |x| at("Giddings", &[0.0, 15.0, 1.0, 1.0], x);
    assert!(close(around(15.0 - 1e-9), around(15.0 + 1e-9), 1e-8));
    // FraserSuzuki: a Gaussian for a3 = 0, the baseline beyond its end.
    for (a3, tol) in [(0.0, 1e-15), (1e-12, 1e-11), (-1e-12, 1e-11)] {
        assert!(close(at("FraserSuzuki", &[1.0, 2.0, 3.0, 0.5, a3], 2.25), 2.5, tol), "{a3}");
    }
    assert_eq!(at("FraserSuzuki", &[1.0, 2.0, 3.0, 0.5, 0.5], 1.4), 1.0);
    // PWL2Hinge: two straight lines for a sharp bend, no overflow far from it.
    assert_eq!(at("PWL2Hinge", &[1.0, 2.0, 5.0, 5.0, 0.0], 7.0), 11.0);
    assert!(close(at("PWL2Hinge", &[1.0, 2.0, 5.0, 5.0, 1e-3], 7.0), 11.0, 1e-14));
    assert_eq!(at("PWL2Hinge", &[1.0, 2.0, 5.0, 5.0, 1e-3], 3.0), -3.0);
    // Dose response at zero dose.
    assert_eq!(at("EC50Shift", &[2.0, 9.0, 5.0, 1.0, 3.0], 0.0), 2.0);
    assert_eq!(at("EC50Shift", &[2.0, 9.0, 5.0, 1.0, -3.0], 0.0), 9.0);
    // Tight binding: digits are kept with much inhibitor, where y -> V0 Kap / x.
    let y = at("NoncompetitiveInhibition", &[100.0, 1.0, 1e-3, 1e-3, 1e9], 1e6);
    assert!(close(y, 100.0 / (1.0 + 1e-9) * 1e-3 / (1e6 + 1e-3 - 1e-3), 1e-12), "{y}");
    // No inhibitor: the plain Michaelis-Menten rate.
    assert!(close(at("MixedInhibition2", &[100.0, 0.5, 0.1, 2.0, 0.5, 0.0], 2.0), 80.0, 1e-14));
    assert_eq!(at("CompetitiveInhibition2", &[150.0, 4.0, 2.0, 1.0, 3.0], 0.0), 0.0);
    assert_eq!(at("UncompetitiveInhibition2", &[150.0, 4.0, 2.0, 1.0, 3.0], 0.0), 0.0);
    // CompetitiveBinding: two ligands with the same rates have no difference to divide by.
    let p = |i: f64| [1e7, 2.0, 0.1, 1e7, i, 0.1 + 0.02, 1050.0];
    let (at0, near) = (at("CompetitiveBinding", &p(0.0), 7.0), at("CompetitiveBinding", &p(1e-9), 7.0));
    assert!(close(at0, near, 1e-8), "{at0} {near}");
    // Without a competitor it is Assoc1conc.
    let alone = at("Assoc1conc", &[0.1, 1e7, 2.0, 1050.0], 7.0);
    assert!(close(at0, alone, 1e-13), "{at0} {alone}");
    // Depletion disappears with few receptors; a lost baseline would show here.
    let free = at("OneSiteTotalDepletion", &[1.0, 1.0, 2e-3, 0.0, 1e-9], 5.0);
    assert!(close(free, 1e-9 * 5.0 / 7.0, 1e-9), "{free}");
}

#[test]
fn known_relations_between_functions() {
    for x in [-7.0, -5.0, -4.2, -1.0] {
        // s = 1 is DoseResp; the half-way point of any s is LogEC50.
        let plain = at("DoseResp", &[3.0, 94.0, -5.0, 0.7], x);
        assert!(close(at("DoseResp5P", &[3.0, 94.0, -5.0, 0.7, 1.0], x), plain, 1e-13));
        // F = 50 and ratio = 1 change nothing.
        assert!(close(at("DoseRespEC", &[-5.0, 50.0, 3.0, 94.0, 0.7], x), plain, 1e-13));
        assert!(close(at("DoseRespShift", &[-5.0, 1.0, 3.0, 94.0, 0.7], x), plain, 1e-13));
        // The absolute response of a baseline equal to the bottom is the relative one.
        assert!(close(at("DoseRespAbsIC50", &[3.0, 94.0, -5.0, 0.7, 3.0], x), plain, 1e-13));
    }
    for s in [0.3, 1.0, 1.5, 4.0] {
        assert!(close(at("DoseResp5P", &[3.0, 94.0, -5.0, 0.7, s], -5.0), 48.5, 1e-13), "{s}");
        assert!(close(at("LogisticRichard5", &[3.0, 94.0, 0.1, 0.7, s], 0.1), 48.5, 1e-13), "{s}");
    }
    // ECF is the dose of F percent of the span.
    assert!(close(at("ECanything", &[0.2, 80.0, 200.0, 3000.0, 0.9], 0.2), 200.0 + 0.8 * 2800.0, 1e-13));
    assert!(close(at("DoseRespEC", &[-6.0, 20.0, 2.0, 92.0, 0.8], -6.0), 20.0, 1e-13));
    // Partial inhibition that is complete (beta = 0, alpha infinite) is full inhibition.
    for x in [0.0, 0.3, 4.0] {
        let full = at("NoncompetitiveFull", &[80.0, 2.0, 4.0, 8.0], x);
        assert!(close(at("NoncompetitivePartial", &[80.0, 4.0, 2.0, 8.0, 0.0], x), full, 1e-13));
        let full = at("CompetitiveFull", &[80.0, 4.0, 2.0, 8.0], x);
        assert!(close(at("CompetitivePartial", &[80.0, 4.0, 2.0, 8.0, 1e300], x), full, 1e-13));
        // The pairs with 1 and 2 are the same rate with the other concentration on the axis.
        let pair = at("MixedPartial2", &[80.0, 4.0, 2.0, x, 0.4, 3.0], 8.0);
        assert!(close(at("MixedPartial", &[80.0, 4.0, 2.0, 8.0, 0.4, 3.0], x), pair, 1e-13));
        let pair = at("Nonessencial2", &[80.0, 4.0, 2.0, 0.4, 3.0, x], 8.0);
        assert!(close(at("Nonessencial", &[80.0, 4.0, 2.0, 0.4, 3.0, 8.0], x), pair, 1e-13));
    }
}

#[test]
fn derived_parameters_use_base_ten_logarithms() {
    let d = derived("DoseResp5P", &[3.0, 94.0, -5.0, 0.7, 1.5]);
    let names: Vec<&str> = d.keys().map(String::as_str).collect();
    assert_eq!(names, ["EC10", "EC20", "EC50", "EC80", "EC90", "span"]);
    for (n, part) in [("EC10", 0.1), ("EC20", 0.2), ("EC50", 0.5), ("EC80", 0.8), ("EC90", 0.9)] {
        let y = at("DoseResp5P", &[3.0, 94.0, -5.0, 0.7, 1.5], d[n].log10());
        assert!(close(y, 3.0 + part * 91.0, 1e-12), "{n}: {y}");
    }
    assert_eq!(d["span"], 91.0);
    assert_eq!(derived("AllostericShift", &[0.05, 0.01, 1000.0, 1.0, 2.0, 0.1, 1.0])["logAlpha"], 3.0);
    let ik = derived("PIPlatt", &[4.03, 0.03])["Ik"];
    assert!(close(at("PIPlatt", &[4.03, 0.03], ik), 4.03 / 2.0, 1e-13), "{ik}");
    let ik = derived("PIWebb", &[4.03, 0.03])["Ik"];
    assert!(close(at("PIWebb", &[4.03, 0.03], ik), 4.03 / 2.0, 1e-13), "{ik}");
    // Every derived formula works with the function's own sample values.
    for (name, _) in reference() {
        let sample = &simulate::initial_params(&library::get(&name).unwrap());
        for (n, v) in derived(&name, sample) {
            assert!(v.is_finite(), "{name}: {n} = {v}");
        }
    }
}

#[test]
fn bounds_follow_the_pages() {
    let bound = |name: &str, p: &str| {
        let f = library::get(name).unwrap();
        let s = f.params.iter().find(|s| s.name == p).unwrap_or_else(|| panic!("{name} has no {p}")).clone();
        (s.lower, s.upper)
    };
    assert_eq!(bound("DoseRespEC", "F"), (Some(0.0), Some(100.0)));
    assert_eq!(bound("BiphasicConcentration", "p"), (Some(0.0), Some(1.0)));
    assert_eq!(bound("SquareWaveMod", "duty"), (Some(0.0), Some(1.0)));
    assert_eq!(bound("CompetitiveFull", "Ki"), (Some(0.0), None));
    assert_eq!(bound("PearsonIV", "m"), (Some(0.5), None));
    assert_eq!(bound("DoseResp5P", "LogEC50"), (None, None));
}

/// Simulate Curve shows each added function on a range with its shape in it.
#[test]
fn sample_curves_show_a_shape() {
    for (name, _) in reference() {
        let f = library::get(&name).unwrap();
        let s = library::sample(&name).unwrap_or_else(|| panic!("{name} has no sample values"));
        assert_eq!(simulate::initial_params(&f), s.params, "{name}");
        for (p, v) in f.params.iter().zip(&s.params) {
            assert!(p.lower.is_none_or(|b| *v >= b) && p.upper.is_none_or(|b| *v <= b), "{name}: {} = {v}", p.name);
        }
        let (from, to, n) = simulate::default_range(&f);
        assert_eq!((from, to), (s.from, s.to), "{name}");
        let ys: Vec<f64> = (0..n).map(|i| f.eval(&s.params, from + (to - from) * i as f64 / 199.0)).collect();
        assert!(ys.iter().all(|y| y.is_finite()), "{name}");
        let (lo, hi) = ys.iter().fold((f64::MAX, f64::MIN), |(l, h), v| (l.min(*v), h.max(*v)));
        assert!(hi - lo > 0.05 * hi.abs().max(lo.abs()), "{name} is flat: {lo} to {hi}");
    }
}

/// Data without a shape must not stop the program: a fit from any guess ends with a result or a message.
#[test]
fn starting_values_survive_data_without_a_shape() {
    let shapes: [(&str, fn(f64) -> f64); 4] =
        [("constant", |_| 2.0), ("zero", |_| 0.0), ("negative", |x| -3.0 - x), ("alternating", |x| (4.0 * x).sin())];
    for e in library::list() {
        let f = library::get(&e.name).unwrap();
        let Some(init) = f.init.clone() else { continue };
        for n in [1usize, 2, 3, 14] {
            for (what, shape) in &shapes {
                for start in [-3.0, 0.0] {
                    let x: Vec<f64> = (0..n).map(|i| start + 0.5 * i as f64).collect();
                    let y: Vec<f64> = x.iter().map(|v| shape(*v)).collect();
                    let p = init(&x, &y);
                    assert_eq!(p.len(), f.params.len(), "{} on {what} data, {n} points", e.name);
                }
            }
        }
    }
}
