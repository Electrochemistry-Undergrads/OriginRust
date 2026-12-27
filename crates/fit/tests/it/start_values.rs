//! Fits from the automatic starting values reach the same curve wherever the data lie and in whatever unit they are.
//!
//! `cases.rs` has one data set per library function: a true curve plus 0.5 % of its range times `sin(37 i)`.
//! `fixtures/start_values.rs` has the smallest sum of squares that scipy finds for each (`tools/start-values-ref.py`).
//! The data are moved and rescaled in the ways the function can follow, and the sum of squares must follow by the
//! square of the Y unit. See `docs/spec/fitting.md`, section 5.

#[path = "../start_values/cases.rs"]
pub mod cases;
#[path = "../fixtures/start_values.rs"]
mod fx;

use argos_fit::library;
use argos_fit::nlsf::{FitOptions, fit};
use argos_fit::report::FitReport;
use cases::{CASES, Case};

/// `x -> x0 + xu x`, `y -> y0 + yu y`.
#[derive(Clone, Copy, Debug)]
struct Change {
    x0: f64,
    xu: f64,
    y0: f64,
    yu: f64,
}

const NONE: Change = Change { x0: 0.0, xu: 1.0, y0: 0.0, yu: 1.0 };

fn data(c: &Case, h: Change) -> (Vec<f64>, Vec<f64>) {
    let f = library::get(c.name).unwrap();
    let n = if c.name == "Poisson" { 13 } else { 60 };
    let x: Vec<f64> = (0..n).map(|i| c.x0 + (c.x1 - c.x0) * i as f64 / (n - 1) as f64).collect();
    let v: Vec<f64> = x.iter().map(|&x| f.eval(c.truth, x)).collect();
    let (lo, hi) = v.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), &v| (lo.min(v), hi.max(v)));
    let size = 0.005 * if hi > lo { hi - lo } else { hi.abs() };
    let y = v.iter().enumerate().map(|(i, v)| h.y0 + h.yu * (v + size * (37.0 * (i + 1) as f64).sin())).collect();
    (x.iter().map(|x| h.x0 + h.xu * x).collect(), y)
}

/// The sum of squares of the automatic fit over the smallest one, and the report.
fn run(c: &Case, h: Change) -> Result<(f64, FitReport), String> {
    run_for(c, h, FitOptions::default().max_iterations)
}

fn run_for(c: &Case, h: Change, max_iterations: usize) -> Result<(f64, FitReport), String> {
    let (x, y) = data(c, h);
    let o = FitOptions { max_iterations, ..FitOptions::default() };
    let r = fit(&library::get(c.name).unwrap(), &x, &y, &o).map_err(|e| e.to_string())?;
    let smallest = fx::SMALLEST.iter().find(|s| s.0 == c.name).expect("run tools/start-values-ref.py").1;
    Ok((r.stats.rss / h.yu / h.yu / smallest, r))
}

/// The warnings of a fit that did not get anywhere.
const LOST: [&str; 5] =
    ["not a minimum", "no effect on the curve", "horizontal line here", "enough digits", "R-Square below 0"];

fn lost(r: &FitReport) -> bool {
    LOST.iter().any(|l| r.warnings.iter().any(|w| w.contains(l)))
}

/// Runs every case with every change on four threads and lists what did not reach the smallest sum of squares.
fn all_reach(what: &[(&'static Case, Change)]) {
    let bad: Vec<String> = std::thread::scope(|s| {
        let part = |k: usize| what.iter().skip(k).step_by(4);
        let threads: Vec<_> = (0..4)
            .map(|k| {
                s.spawn(move || {
                    let one = |&(c, h): &(&Case, Change)| match run_for(c, h, iterations(c)) {
                        Ok((q, r)) if q < limit(c) && !lost(&r) => None,
                        Ok((q, r)) => Some(format!("{} {h:?}: {q} times the smallest, {:?}", c.name, r.warnings)),
                        Err(e) => Some(format!("{} {h:?}: {e}", c.name)),
                    };
                    part(k).filter_map(one).collect::<Vec<String>>()
                })
            })
            .collect();
        threads.into_iter().flat_map(|t| t.join().unwrap()).collect()
    });
    assert!(bad.is_empty(), "{} of {}:\n{}", bad.len(), what.len(), bad.join("\n"));
}

/// Fewer than usual, to keep the tests fast: a former start that leads nowhere uses them all. These need more.
fn iterations(c: &Case) -> usize {
    if ["ExpGro2", "ExpGrow2", "Allometric2", "Freundlich3P", "LangmuirEXT2"].contains(&c.name) { 400 } else { 60 }
}

/// 0.1 %: the last digits of the moved data. Three exponentials with nearby times end in a long flat valley, where both
/// programs stop somewhere.
fn limit(c: &Case) -> f64 {
    if c.name == "ExpGro3" { 1.1 } else { 1.001 }
}

/// Functions that have no starting values from the data, so no case here, and why. Where the user knows a concentration or
/// a constant, the page asks for it to be typed and held, and the rest start at 1 (`documented.rs`, `init_for`).
const NO_GUESS: &[(&str, &[&str])] = &[
    (
        "a concentration of an inhibitor, an activator, a substrate or a ligand that the user knows: the page asks\
         for it to be typed and held. No guess from the data is written for these families yet (their Vmax and Km\
         start at 1).",
        &[
            "AllostericModulator",
            "AllostericShift",
            "AllostericShiftLog",
            "CompetitiveBinding",
            "CompetitiveInhibition",
            "CompetitiveInhibition2",
            "CompetitivePartial",
            "CompetitivePartial2",
            "CompetitiveFull2",
            "GaddumSchildShift",
            "GaddumSchildShiftLog",
            "MixedFull",
            "MixedFull2",
            "MixedInhibition",
            "MixedInhibition2",
            "MixedPartial",
            "MixedPartial2",
            "Mixed",
            "Mixed2",
            "NoncompetitiveFull2",
            "NoncompetitiveInhibition",
            "NoncompetitiveInhibition2",
            "NoncompetitivePartial",
            "NoncompetitivePartial2",
            "Nonessencial",
            "Nonessencial2",
            "UncompetitiveFull2",
            "UncompetitiveInhibition",
            "UncompetitiveInhibition2",
            "UncompetitivePartial",
            "UncompetitivePartial2",
            "Catalytic",
            "Catalytic2",
            "Specific",
            "Specific2",
            "TightInhib",
            "OneSiteAlloModShift",
        ],
    ),
    (
        "Em and Tau (or logTau) trade off on one curve: a grid over the data cannot tell the top from the depletion, so\
         these start at 1 until the user types a concentration.",
        &["OperationalDepletion", "OperationalDepletionLog"],
    ),
    (
        "a concentration of the ligand, the total binding or the volume of the experiment (Hotnm, Hot, SpAct, KdnM,\
         V, H1, H2) that the user knows and types. No guess from the data is written for the Kd yet.",
        &["Assoc1conc", "AssocThenDissoc", "OneSiteLigandDepletion", "OneSiteTotalDepletion", "TwoSiteCompFitKi"],
    ),
    (
        "a second substrate or a second concentration of a bi-substrate reaction, which the user types and holds.\
         No guess from the data is written yet.",
        &[
            "OrderedBiBiSequential",
            "OrderedBiBiSequential2",
            "PingPongBiBiSequential",
            "PingPongBiBiSequential2",
            "RandomBiBiSequential",
            "RandomBiBiSequential2",
        ],
    ),
    (
        "the gas constant and the temperature of the formula (1.98 and 298 K on the sample curve of the page), and\
         the energy of the transition. No guess from the data is written yet.",
        &["ChemDena", "ThermDena"],
    ),
    (
        "no guess from the data written yet: six time constants (three growths, two decays) and the time of the switch are\
         on one curve, too many for a grid. Its decay part could start from the two-decay guess; the growth part is not\
         written.",
        &["ExpGrow3Dec2"],
    ),
];

fn no_guess(name: &str) -> bool {
    NO_GUESS.iter().any(|(_, names)| names.contains(&name))
}

#[test]
fn every_function_reaches_the_smallest_sum_of_squares() {
    // A function with starting values from the data has a case (its curve, its X range and the reference of scipy in
    // `fixtures/start_values.rs`). The others are listed in `NO_GUESS` with the reason.
    for i in library::list().iter().filter(|i| i.name != "Poly" && !no_guess(&i.name)) {
        assert!(CASES.iter().any(|c| c.name == i.name), "{} has no case", i.name);
    }
    for (_, names) in NO_GUESS {
        for name in *names {
            assert!(!CASES.iter().any(|c| c.name == *name), "{name} has a case and is listed in NO_GUESS");
        }
    }
    all_reach(&CASES.iter().map(|c| (c, NONE)).collect::<Vec<_>>());
}

/// The functions named in the task (and the new guesses that a unit of Y or an offset once broke), each change by itself.
#[test]
fn functions_that_failed_follow_every_change() {
    let mut what = Vec::new();
    for name in [
        "GaussMod",
        "Weibull3",
        "Chapman",
        "Belehradek",
        "ExpLinear",
        "Log3P1",
        "Sine",
        "DoseResp",
        "Power1",
        "Gauss",
        "ExpAssocDelay2",
        "TwoSiteTotal",
        "BiphasicConcentration",
    ] {
        let c = CASES.iter().find(|c| c.name == name).unwrap();
        let has = |k| c.follows.contains(k);
        if has('S') {
            what.extend([1e3, 1e6, 1.7e9].map(|x0| (c, Change { x0, ..NONE })));
        }
        if has('s') {
            what.extend([-30.0, 100.0, 1e3].map(|x0| (c, Change { x0, ..NONE })));
        }
        what.extend([1e-12, 1e-9, 1e-3, 1e3, 1e9, 1e12].map(|xu| (c, Change { xu, ..NONE })));
        what.extend([1e-12, 1e-6, 1e6, 1e13].map(|yu| (c, Change { yu, ..NONE })));
        if has('O') {
            what.extend([-1e3, 1e6].map(|y0| (c, Change { y0, ..NONE })));
        }
    }
    // Shifts within the length of the data, where most functions keep their usual start.
    let c = CASES.iter().find(|c| c.name == "ExpAssoc").unwrap();
    what.extend([-10.0, 6.0, 18.0].map(|x0| (c, Change { x0, ..NONE })));
    all_reach(&what);
}

/// Every library function, with a shift and a unit at once.
#[test]
fn every_function_follows_a_shift_and_a_unit() {
    let mut what = Vec::new();
    for c in CASES {
        let has = |k| c.follows.contains(k);
        let shift = match c.name {
            // `1 - exp(-k x)` nears 1: from k x = 24 on (here k = 1) the two phases of ExpAssoc cannot be told from the
            // offset any more, and from 37 on it is 1 to every digit.
            "ExpAssoc" => 22.0,
            "Asymptotic7" => 44.0,
            // x^5 near 1000 leaves too few digits for the residuals.
            "Poly5" => 100.0,
            _ if has('S') => 1000.0,
            _ if has('s') => 100.0,
            _ => 0.0,
        };
        let xu = if has('X') { 1e-9 } else { 1.0 };
        let yu = if has('Y') { 1e9 } else { 1.0 };
        let y0 = if has('O') { 100.0 * yu } else { 0.0 };
        what.push((c, Change { x0: shift * xu, xu, y0, yu }));
    }
    all_reach(&what);
}

/// The starting values themselves move with the data: the first curve is as far from the data as before. (Not for the
/// functions that are first fitted to moved data, such as PWL3: those start at the minimum.)
#[test]
fn the_first_curve_moves_with_the_data() {
    let first = |c: &Case, h: Change| {
        let (x, y) = data(c, h);
        let o = FitOptions { max_iterations: 0, ..FitOptions::default() };
        fit(&library::get(c.name).unwrap(), &x, &y, &o).unwrap().stats.rss / h.yu / h.yu
    };
    for name in ["GaussMod", "Weibull3", "Belehradek", "Log3P1", "Extreme", "Step", "SRichards2", "ECS", "VFT"] {
        let c = CASES.iter().find(|c| c.name == name).unwrap();
        let near = first(c, NONE);
        for h in [Change { x0: 1e4, ..NONE }, Change { xu: 1e-9, ..NONE }, Change { yu: 1e9, ..NONE }] {
            let moved = first(c, h);
            assert!((moved / near - 1.0).abs() < 1e-3, "{name} {h:?}: {moved} for {near}");
        }
    }
}

/// Where the function cannot follow the data, or a typed starting value is far off, the fit says so.
#[test]
fn a_fit_that_cannot_reach_the_minimum_says_so() {
    let case = |name: &str| CASES.iter().find(|c| c.name == name).unwrap();
    // The amplitude would be exp(5e5); the base of the power is 1 or 0 to the last digit; a cube of 1e6 leaves no digits.
    let cannot = [
        ("ExpDec1", Change { x0: 1e6, ..NONE }),
        ("Asymptotic1", Change { x0: 1e6, ..NONE }),
        ("Exp2P", Change { xu: 1e12, ..NONE }),
        ("Asymptotic1", Change { xu: 1e-9, ..NONE }),
        ("BoxLucas1Mod", Change { xu: 1e-9, ..NONE }),
        ("ExpAssoc", Change { x0: 25.0, ..NONE }),
        ("ExpAssoc", Change { x0: 1e3, ..NONE }),
        ("ExpLinear", Change { x0: 1e6, ..NONE }),
        ("Shah", Change { x0: 1e6, ..NONE }),
        ("Cubic", Change { x0: 1e6, ..NONE }),
        ("Parabola", Change { x0: 1.7e9, ..NONE }),
    ];
    for (name, h) in cannot {
        let (q, r) = run(case(name), h).unwrap();
        assert!(q > 1.001 && lost(&r), "{name} {h:?}: {q} {:?}", r.warnings);
    }
    let e = run(case("Exponential"), Change { x0: 1e6, ..NONE }).unwrap_err();
    assert!(e.contains("subtract a constant from X"), "{e}");
    // Starting values of another unit: Log3P1 at Y near 1e13 once came back with its starting values after one step.
    let typed = [
        ("Log3P1", vec![1.0, 1.0, 1.0], Change { yu: 1e13, ..NONE }),
        ("Power1", vec![0.0, 1.0, 1.0], Change { x0: 1.7e9, ..NONE }),
    ];
    for (name, start, h) in typed {
        let (x, y) = data(case(name), h);
        let mut f = library::get(name).unwrap();
        f.params.iter_mut().zip(&start).for_each(|(p, v)| p.initial = *v);
        let r = fit(&f, &x, &y, &FitOptions::default()).unwrap();
        assert!(lost(&r), "{name}: R2 {} {:?}", r.stats.r_squared, r.warnings);
    }
}

/// The functions that miss the smallest sum of squares for some change in `survey`, and why.
const HARD: &[(&str, &[&str])] = &[
    (
        "an exponential without an offset of X: far from zero its amplitude leaves the range or the digits of a number",
        &[
            "Asymptotic2",
            "Asymptotic5",
            "Asymptotic7",
            "Exp2PMod1",
            "Exp3P2",
            "ExpAssoc",
            "ExpDec1",
            "ExpGro1",
            "ExpGro2",
            "ExpGro3",
            "ExpLinear",
            "Exponential",
            "Lanczos3",
            "MnMolecular1",
            "Reich",
            "SineDamp",
            "SLogistic2",
            "SLogistic3",
            "Stirling",
            "YldFert1",
        ],
    ),
    (
        "a base to the power X: 0 or 1 to every digit in a very small or large unit, and the line above",
        &["Asymptotic1", "Asymptotic4", "BoxLucas1Mod", "Exp1p2Md", "Exp1P4Md", "Exp2P", "Shah", "YldFert"],
    ),
    (
        "powers of X far from zero: their difference leaves no digits",
        &["Cubic", "Parabola", "Poly4", "Poly5", "Holliday", "Holliday1", "Rational5"],
    ),
    (
        "Origin's equal split of the amplitude, kept near zero; beyond that the first line",
        &["ExpDec2", "ExpDec3", "ExpDecay2", "ExpDecay3"],
    ),
    (
        "the centre also divides the amplitude: a flat valley, in which the fit can crawl to the iteration limit",
        &["HVL"],
    ),
    ("the bound 0 of a place on the axis, which Origin's file sets as well", &["SLogistic4", "VFT"]),
];

/// Misses that one change makes impossible, and only that change: why, the function, and the changes it covers. The
/// fit cannot find a true value outside its bound, or a number that the computer cannot hold.
const HARD_WHEN: &[(&str, &str, fn(&Change) -> bool)] = &[
    // With the pKa on its bound the fit also stops above the best value within the bounds (and warns): by 12 % for
    // BellShaped, 10 % for SinglepKaFalling, 2 % for SinglepKaRising and 21 % for SinglepKaOffset, from other starting
    // values too. (An open point of the fit with bounds, not of the start.)
    ("the true pKa, 5, comes below its bound 0", "BellShaped", |h| 5.0 + h.x0 < 0.0),
    ("the true pKa, 6.5, comes below its bound 0", "SinglepKaFalling", |h| 6.5 + h.x0 < 0.0),
    ("the true pKa, 6.5, comes below its bound 0", "SinglepKaRising", |h| 6.5 + h.x0 < 0.0),
    ("the true pKa, 6.5, comes below its bound 0", "SinglepKaOffset", |h| 6.5 + h.x0 < 0.0),
    ("the true offset, 15, comes below its bound 0", "FirstOrderOffset", |h| 15.0 + h.y0 < 0.0),
    ("the true y0, 15, comes below its bound 0", "SingleExpOffset", |h| 15.0 + h.y0 < 0.0),
    ("the true Vlim1, 100, comes below its bound 0", "SinglepKaOffset", |h| 100.0 + h.y0 < 0.0),
    (
        "X is a log10 concentration, here up to -6: above 308 the power 10^x leaves the range of numbers",
        "OneSiteHomologous",
        |h| h.x0 - 6.0 > 308.0,
    ),
];

/// The misses in `survey` whose only warning is about dependent parameters, or that have none: a side minimum, or one that
/// is above the smallest sum of squares by a few parts in a thousand. The fit cannot know that a smaller one exists.
/// In ExpAssoc and Asymptotic7 at X = 100 the two rates have used up the digits of `1 - exp(-k x)`: singular matrix or
/// dependent parameters.
const QUIET: &[&str] = &["Asymptotic7", "ExpAssoc", "ExpDec2", "ExpDecay2", "SLogistic4"];

/// Every function with every change it can follow, one at a time; only those in `HARD` may miss, and only those in `QUIET`
/// without a warning that the minimum was not reached. Prints what does not reach the smallest sum of squares and the
/// totals of `docs/tasks/T749-start-values-any-unit.md`.
#[test]
#[ignore = "a survey that prints; takes a minute or two"]
fn survey() {
    let mut what = Vec::new();
    for c in CASES {
        what.push((c, NONE));
        let has = |k: &[char]| c.follows.contains(k);
        if has(&['S', 's']) {
            what.extend([1e2, 1e3, 1e6, 1.7e9].map(|x0| (c, Change { x0, ..NONE })));
            what.extend([-0.5, 0.3, 0.9].map(|t| (c, Change { x0: t * (c.x1 - c.x0), ..NONE })));
        }
        if has(&['X', 'x']) {
            what.extend([1e-12, 1e-9, 1e-3, 1e3, 1e9, 1e12].map(|xu| (c, Change { xu, ..NONE })));
        }
        if has(&['Y']) {
            what.extend([1e-12, 1e-6, 1e6, 1e12].map(|yu| (c, Change { yu, ..NONE })));
        }
        if has(&['O']) {
            what.extend([-1e3, 1e6].map(|y0| (c, Change { y0, ..NONE })));
        }
    }
    let (mut reached, mut refused, mut silent) = (0, 0, 0);
    let mut unexpected = Vec::new();
    let says_so = |r: &FitReport| lost(r) || r.warnings.iter().any(|w| w.contains("iteration limit"));
    let mut whole: Vec<&str> = CASES.iter().map(|c| c.name).collect();
    for &(c, h) in &what {
        let line = match run(c, h) {
            Ok((q, r)) if q < limit(c) => {
                reached += 1;
                if lost(&r) {
                    println!("WARNS THOUGH REACHED {} {h:?}: {q} {:?}", c.name, r.warnings);
                }
                continue;
            }
            Ok((q, r)) => {
                if !says_so(&r) {
                    silent += 1;
                    if !QUIET.contains(&c.name) {
                        unexpected.push(format!("{} {h:?} does not say that it missed", c.name));
                    }
                }
                format!("{q:.4} R2 {:.4} {:?}", r.stats.r_squared, r.warnings)
            }
            Err(e) => {
                refused += 1;
                e
            }
        };
        let hard = HARD.iter().any(|h| h.1.contains(&c.name)) || HARD_WHEN.iter().any(|e| e.1 == c.name && (e.2)(&h));
        if !hard {
            unexpected.push(format!("{} {h:?}: {line}", c.name));
        }
        whole.retain(|n| *n != c.name);
        println!("{} {h:?}: {line}", c.name);
    }
    println!(
        "TOTAL {} fits, {reached} reached, {refused} refused, {silent} wrong without saying so; {} of {} functions whole",
        what.len(),
        whole.len(),
        CASES.len()
    );
    assert!(unexpected.is_empty(), "{}", unexpected.join("\n"));
}

/// A reflection of X (X -> -X, with the EC50 of the curve negated) is the same curve. A fit of LogisticRichard5 on negative
/// X from its automatic start reaches the sum of squares of the fit on the positive X.
#[test]
fn a_reflected_x_gives_the_same_curve() {
    let c = CASES.iter().find(|c| c.name == "LogisticRichard5").unwrap();
    let f = library::get(c.name).unwrap();
    let o = FitOptions::default();
    let (x, y) = data(c, NONE);
    let (xr, yr) = data(c, Change { xu: -1.0, ..NONE });
    let a = fit(&f, &x, &y, &o).unwrap().stats.rss;
    let b = fit(&f, &xr, &yr, &o).unwrap().stats.rss;
    assert!(b < a * 1.001 && a < b * 1.001, "positive X {a}, negative X {b}");
}

/// Square waves with random levels, phase, period and duty, few and many rows: the fit from its own start reaches a sum of
/// squares no more than 1 % above that of the true wave. The fit has no gradient in the edges, so the start must place
/// each of them between the right two rows: with 5000 rows an edge that is five rows off doubles the sum.
#[test]
fn random_square_waves_reach_their_true_wave() {
    // Rows, the numbers of periods, the duties of SquareWaveMod, the noise (Gaussian, parts of the height), the waves.
    let sets = [
        (60, (3.0f64, 11.0f64), (0.2, 0.8), 0.005, 40),
        (60, (0.4, 2.0), (0.2, 0.8), 0.005, 40),
        (500, (3.0, 50.0), (0.2, 0.8), 0.005, 40),
        (5000, (3.0, 10.0), (0.2, 0.8), 0.005, 40),
        (5000, (100.0, 400.0), (0.2, 0.8), 0.005, 20),
        (5000, (5.0, 20.0), (0.005, 0.02), 0.005, 20),
        (100_000, (5.0, 20.0), (0.2, 0.8), 0.005, 5),
        // Single rows are now nearer to the other level.
        (5000, (3.0, 10.0), (0.2, 0.8), 0.2, 20),
    ];
    let mut seed = 88172645463325252u64;
    let mut next = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed >> 11) as f64 / (1u64 << 53) as f64
    };
    let mut bad = Vec::new();
    for (n, periods, duties, noise, waves) in sets {
        let x: Vec<f64> = (0..n).map(|i| -1.0 + 9.0 * i as f64 / (n - 1) as f64).collect();
        for name in ["SquareWave", "SquareWaveMod"] {
            let f = library::get(name).unwrap();
            for _ in 0..waves {
                let b = 0.5 + 2.0 * next();
                let height = 1.0 + 3.0 * next();
                let period = 9.0 / (periods.0 * (periods.1 / periods.0).powf(next()));
                let mut truth = vec![b + height, b, -1.0 + period * next(), period];
                if name == "SquareWaveMod" {
                    truth.insert(3, duties.0 + (duties.1 - duties.0) * next());
                }
                let mut gauss = || (-2.0 * (1.0 - next()).ln()).sqrt() * (std::f64::consts::TAU * next()).cos();
                let y: Vec<f64> = x.iter().map(|&x| f.eval(&truth, x) + noise * height * gauss()).collect();
                let rss = |p: &[f64]| -> f64 { x.iter().zip(&y).map(|(&x, &y)| (f.eval(p, x) - y).powi(2)).sum() };
                let guess = (f.init.as_ref().unwrap())(&x, &y);
                // The whole fit is slow with many rows; it does not move the edges.
                let from =
                    if n > 5000 { rss(&guess) } else { fit(&f, &x, &y, &FitOptions::default()).unwrap().stats.rss };
                let part = from / rss(&truth);
                if part.is_nan() || part > 1.01 {
                    bad.push(format!(
                        "{name} {n} rows, noise {noise}: {part} times that of {truth:?}, guess {guess:?}"
                    ));
                }
            }
        }
    }
    assert!(bad.is_empty(), "{} misses:\n{}", bad.len(), bad.join("\n"));
}

/// Square waves of 8 rows: the start itself must be right. Of two waves that pass the same rows, one can have an edge exactly
/// on a row, which rounding then counts for the wrong level; that once happened in 2 of 100.
#[test]
fn a_short_square_wave_has_no_edge_on_a_row() {
    let mut seed = 88172645463325252u64;
    let mut next = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed >> 11) as f64 / (1u64 << 53) as f64
    };
    let x: Vec<f64> = (0..8).map(|i| 10.0 * f64::from(i) / 7.0).collect();
    let mut bad = Vec::new();
    for name in ["SquareWave", "SquareWaveMod"] {
        let f = library::get(name).unwrap();
        for _ in 0..1000 {
            let period = 10.0 / 2.5f64.powf(next());
            let mut truth = vec![3.0, 1.0, period * next(), period];
            if name == "SquareWaveMod" {
                truth.insert(3, 0.3 + 0.4 * next());
            }
            let y: Vec<f64> = x.iter().map(|&x| f.eval(&truth, x) + 0.02 * (next() - 0.5)).collect();
            let guess = (f.init.as_ref().unwrap())(&x, &y);
            if x.iter().zip(&y).any(|(&x, &y)| (f.eval(&guess, x) - y).abs() > 0.1) {
                bad.push(format!("{name}: {y:?}, guess {guess:?}"));
            }
        }
    }
    assert!(bad.is_empty(), "{} misses, the first: {}", bad.len(), bad[0]);
}

/// Square waves of 500 rows with one bad row, and with a part of X missing: the starting values find the wave. One bad row
/// far above or below once took the place of a level, and one row on the wrong level was taken for a pulse. Over a gap of
/// many periods the number of the next edge was wrong.
#[test]
fn a_bad_row_or_a_gap_does_not_hide_a_square_wave() {
    let mut seed = 88172645463325252u64;
    let mut next = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed >> 11) as f64 / (1u64 << 53) as f64
    };
    // The bad row over the low level 1, in heights of the wave; none: X from 4 to 7 is missing.
    let sets = [Some(1.0), Some(1.9), Some(4.0), Some(1e1), Some(0.0), Some(-0.9), Some(-3.0), None];
    let mut bad = Vec::new();
    for at in sets {
        for name in ["SquareWave", "SquareWaveMod"] {
            let f = library::get(name).unwrap();
            for _ in 0..if at.is_some() { 20 } else { 60 } {
                let (least, most) = if at.is_some() { (3.0f64, 20.0f64) } else { (5.0, 50.0) };
                let period = 10.0 / (least * (most / least).powf(next()));
                let mut truth = vec![3.0, 1.0, period * next(), period];
                if name == "SquareWaveMod" {
                    truth.insert(3, 0.2 + 0.6 * next());
                }
                let mut x: Vec<f64> = (0..500).map(|i| 10.0 * i as f64 / 499.0).collect();
                if at.is_none() {
                    x.retain(|v| !(4.0..=7.0).contains(v));
                }
                let mut y: Vec<f64> = x.iter().map(|&x| f.eval(&truth, x) + 0.02 * (next() - 0.5)).collect();
                if let Some(at) = at {
                    y[(500.0 * next()) as usize] = 1.0 + 2.0 * at;
                }
                let rss = |p: &[f64]| -> f64 { x.iter().zip(&y).map(|(&x, &y)| (f.eval(p, x) - y).powi(2)).sum() };
                let guess = (f.init.as_ref().unwrap())(&x, &y);
                // One or two edges can still be off by a row; each such row adds the squared height, 4. A lost wave has 300.
                let limit = rss(&truth) + 2.5 * 4.0;
                let start = rss(&guess);
                if start.is_nan() || start > limit {
                    bad.push(format!("{name} {at:?}: {} for {}, {truth:?}, guess {guess:?}", rss(&guess), rss(&truth)));
                }
            }
        }
    }
    assert!(bad.is_empty(), "{} misses:\n{}", bad.len(), bad.join("\n"));
}

/// ExpAssoc2 on 1000 rows with a first step that is over within a few rows (its time constant is 0.4 to 0.7 % of the X
/// range). The search for the start looks at 200 of the rows, of which this step has one or two.
#[test]
fn a_fast_first_step_is_found_on_many_rows() {
    let f = library::get("ExpAssoc2").unwrap();
    let x: Vec<f64> = (0..1000).map(|i| 300.0 * i as f64 / 999.0).collect();
    for tau in [1.2, 1.5, 2.1] {
        for second in [60.0, 150.0] {
            let truth = [0.0, second, 20.0, 5.0, 8.0, tau, 40.0];
            let noise: Vec<f64> = (0..x.len()).map(|i| 0.065 * (37.0 * (i + 1) as f64).sin()).collect();
            let y: Vec<f64> = x.iter().zip(&noise).map(|(x, e)| f.eval(&truth, *x) + e).collect();
            let r = fit(&f, &x, &y, &FitOptions::default()).unwrap();
            let part = r.stats.rss / noise.iter().map(|e| e * e).sum::<f64>();
            assert!(part < 1.01, "Tau1 {tau}, TD2 {second}: {part} times the sum of the true curve");
        }
    }
}
