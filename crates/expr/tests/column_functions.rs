//! The column functions of T808. "Page" numbers are the ones OriginLab prints on the function's page
//! (docs.originlab.com/labtalk/ref/<name>-func/); the others were computed with numpy and scipy.

use argos_expr::{Expr, SimpleHost};

const NA: f64 = f64::NAN;

/// Our own data: `X` and `Y` of 12 rows.
const X: [f64; 12] = [2.5, 4.0, 3.0, 7.0, 8.0, 6.5, 9.0, 12.0, 11.0, 10.0, 14.0, 13.0];
const Y: [f64; 12] = [1.0, 3.0, 2.0, 5.0, 9.0, 7.0, 6.0, 10.0, 12.0, 8.0, 15.0, 13.0];

fn run(formula: &str, cols: &[(&str, &[f64])], rows: usize) -> Vec<f64> {
    let mut host = SimpleHost::new();
    for (name, data) in cols {
        host = host.short(name, data);
    }
    Expr::parse(formula)
        .unwrap_or_else(|e| panic!("{formula}: {e}"))
        .eval_rows(&host, rows)
        .unwrap_or_else(|e| panic!("{formula}: {e}"))
}

#[track_caller]
fn same(got: &[f64], want: &[f64], tol: f64) {
    assert_eq!(got.len(), want.len(), "{got:?}");
    for (g, w) in got.iter().zip(want) {
        let ok = if w.is_nan() { g.is_nan() } else { (g - w).abs() <= tol * w.abs().max(1.0) };
        assert!(ok, "{got:?}\nwant {want:?}");
    }
}

#[track_caller]
fn one(formula: &str, want: f64, tol: f64) {
    same(&run(formula, &[("X", &X), ("Y", &Y)], 1), &[want], tol);
}

#[track_caller]
fn column(formula: &str, data: &[f64], want: &[f64], tol: f64) {
    same(&run(formula, &[("A", data)], want.len()), want, tol);
}

#[test]
fn statistics_match_scipy() {
    let cases = [
        ("skew(col(X))", -0.157729749327),
        ("kurt(col(X))", -1.147810559406),
        ("geomean(col(X))", 7.318563952986),
        ("harmean(col(X))", 6.189581260869),
        ("geosd(col(X))", 1.777513500595),
        ("mad(col(X))", 3.166666666667),
        ("lcl(col(X))", 5.878779062913),
        ("ucl(col(X), 0.9)", 10.336116828134),
        ("slope(col(X), col(Y))", 1.094416243655),
        ("intercept(col(X), col(Y))", -1.536802030457),
        ("forecast(20, col(X), col(Y))", 20.35152284264),
        ("correl(col(X), col(Y))", 0.952091218209),
        ("cov(col(X), col(Y))", 16.333333333333),
        ("mae(col(X), col(Y))", 1.333333333333),
        ("mbe(col(X), col(Y))", -0.75),
        ("rmse(col(X), col(Y))", 1.541103500742),
        ("rms(col(X))", 9.117291264405),
        ("ss(col(X))", 164.166666666667),
        ("confidence(0.05, 1.5, 100, 2)", 0.297632542738),
    ];
    for (f, want) in cases {
        one(f, want, 1e-9);
    }
    same(
        &run("percentile(col(X), col(P))", &[("X", &X), ("P", &[10.0, 25.0, 50.0, 90.0])], 4),
        &[3.0, 5.25, 8.5, 13.0],
        1e-12,
    );
    // One percentage gives one number, in every row.
    same(&run("percentile(col(X), 25)", &[("X", &X)], 2), &[5.25, 5.25], 1e-12);
    // numpy's averaged_inverted_cdf, closest_observation, inverted_cdf and weibull at 0.5 of 12 values.
    for (method, want) in [(0, 8.5), (1, 8.0), (2, 8.0), (3, 8.5), (4, 8.0), (5, 8.5)] {
        one(&format!("median(col(X), {method})"), want, 1e-12);
    }
}

#[test]
fn numbers_printed_on_origins_pages() {
    let ds: [f64; 10] = [1.0, 2.0, 3.0, 2.0, 3.0, 4.0, 5.0, 6.0, 4.0, 8.0];
    column("kurt(col(A))", &ds, &[0.39502164502164], 1e-12);
    column("skew(col(A))", &ds, &[0.7801057548373], 1e-12);
    one("confidence(0.05, 1.5, 100)", 0.29399459768101, 1e-12);
    // countif, sumif, averageif, maxifs, minifs on data(1,32).
    let a: Vec<f64> = (1..=32).map(f64::from).collect();
    let cond = "\"col(A) > 5 && col(A) < 10\"";
    for (f, want) in [("countif", 4.0), ("sumif", 30.0), ("averageif", 7.5), ("maxifs", 9.0), ("minifs", 6.0)] {
        column(&format!("{f}(col(A), {cond})"), &a, &[want], 1e-12);
    }
    // table: a = data(1,20), b = data(2,20).
    let vd: Vec<f64> = (1..=20).map(f64::from).collect();
    let vref: Vec<f64> = (2..=20).map(f64::from).collect();
    for (opt, want) in [(1, 6.0), (0, 5.0), (2, 5.0), (-1, 5.3)] {
        same(&run(&format!("table(col(a), col(b), 4.3, {opt})"), &[("a", &vd), ("b", &vref)], 1), &[want], 1e-12);
    }
    // index: 0.5 i^2 for i from 1 to 31.
    let squares: Vec<f64> = (1..=31).map(|i| 0.5 * f64::from(i * i)).collect();
    for (ctrl, want) in [(0, 18.0), (1, 18.0), (2, 19.0)] {
        column(&format!("index(170, col(A), {ctrl})"), &squares, &[want], 0.0);
        column(&format!("index(200, col(A), {ctrl})"), &squares, &[20.0], 0.0);
    }
    column("integrate(col(A))", &[1.0, 2.0, 3.0, 4.0, 5.0], &[0.0, 1.5, 4.0, 7.5, 12.0], 1e-12);
}

#[test]
fn correl_and_cov_of_i_and_its_log() {
    let x: Vec<f64> = (1..=30).map(f64::from).collect();
    let y: Vec<f64> = x.iter().map(|v| v.ln()).collect();
    same(&run("correl(col(X), col(Y))", &[("X", &x), ("Y", &y)], 1), &[0.92064574677971], 1e-12);
    same(&run("cov(col(X), col(Y))", &[("X", &x), ("Y", &y)], 1), &[6.8926313172818], 1e-12);
}

#[test]
fn sumproduct_as_on_origins_page() {
    let a = [1.0, 1.0, 2.0, 2.0, 3.0, 3.0];
    let b = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0];
    let c = [3.0, 4.0, 5.0, 7.0, 9.0, 11.0];
    let cols: [(&str, &[f64]); 3] = [("A", &a), ("B", &b), ("C", &c)];
    for (f, want) in [
        ("sumproduct(col(A), col(B), col(C))", 430.0),
        ("sumproduct(col(A) <= 2, col(B) + col(C))", 29.0),
        ("sumproduct((col(A) <= 2) + col(B) + col(C))", 64.0),
        ("sumproduct((col(A) <= 2) * col(B) + col(C))", 49.0),
        ("sumsq(col(A), col(B))", 119.0),
    ] {
        same(&run(f, &cols, 1), &[want], 1e-12);
    }
}

#[test]
fn moving_averages_print_the_rows_on_origins_pages() {
    let a = [4.0, 8.0, 6.0, -1.0, NA, -3.0, -1.0, 3.0, 4.0, 5.0];
    let b: Vec<f64> = (1..=10).map(f64::from).collect();
    let third = 1.0 / 3.0;
    column(
        "movavg(col(A), 3, 0, 0)",
        &a,
        &[4.0, 6.0, 6.0, 4.25, 13.0 * third, 2.0 * third, -5.0 * third, -third, 0.75, 2.75],
        1e-9,
    );
    column("movavg(col(A), 3, 0, 1)", &a, &[4.0, 6.0, 6.0, 4.25, NA, NA, NA, NA, 0.75, 2.75], 1e-9);
    column(
        "movavg(col(A), 3, 0, 2)",
        &a,
        &[4.0, 6.0, 6.0, 4.25, NA, 2.0 * third, -5.0 * third, -third, 0.75, 2.75],
        1e-9,
    );
    column("tmovavg(col(A), 3, 0)", &a, &[NA, NA, 6.5, 4.75, 0.75, -2.0, -2.5, -0.5, 2.25, 4.0], 1e-12);
    column("tmovavg(col(A), 3, 1)", &a, &[NA, NA, 6.5, 4.75, NA, NA, NA, -0.5, 2.25, 4.0], 1e-12);
    column("tmovavg(col(A), 3, 2)", &a, &[NA, NA, 6.5, 4.75, NA, -3.0, -2.5, -0.5, 2.25, 4.0], 1e-12);
    // movcoef: with a missing value in a window the page prints values past -1.
    let cols: [(&str, &[f64]); 2] = [("A", &a), ("B", &b)];
    for (missing, want) in [
        (0, [NA, 1.0, 0.5, -0.56825, -1.19763, -1.00447, -0.47434, 0.65738, 0.97683, 0.93267]),
        (1, [NA, 1.0, 0.5, -0.56825, NA, NA, NA, NA, 0.97683, 0.93267]),
        (2, [NA, 1.0, 0.5, -0.56825, NA, -1.00447, -0.47434, 0.65738, 0.97683, 0.93267]),
    ] {
        let got = run(&format!("movcoef(col(A), col(B), 3, 0, {missing})"), &cols, 10);
        // Printed with 5 or 6 digits.
        same(&got, &want, 6e-6);
    }
}

#[test]
fn moving_functions_match_numpy() {
    let cases: [(&str, [f64; 12]); 6] = [
        (
            "emovavg(col(A), 4)",
            [NA, NA, NA, 5.275, 6.365, 6.419, 7.4514, 9.27084, 9.962504, 9.9775024, 11.58650144, 12.151900864],
        ),
        (
            "emovavg(col(A), 4, 1)",
            [
                2.5,
                3.1,
                3.06,
                4.636,
                5.9816,
                6.18896,
                7.313376,
                9.1880256,
                9.91281536,
                9.947689216,
                11.5686135296,
                12.14116811776,
            ],
        ),
        (
            "mmovavg(col(A), 4)",
            [
                NA,
                NA,
                NA,
                4.125,
                5.09375,
                5.4453125,
                6.333984375,
                7.75048828125,
                8.562866210938,
                8.922149658203,
                10.191612243652,
                10.893709182739,
            ],
        ),
        ("wmovavg(col(A), col(W))", [NA, NA, NA, 4.75, 6.3, 6.7, 7.85, 9.6, 10.45, 10.6, 12.0, 12.5]),
        (
            "tmovavg(col(A), 5)",
            [
                NA,
                NA,
                NA,
                NA,
                4.611111111111,
                5.944444444444,
                7.0,
                8.055555555556,
                9.222222222222,
                10.277777777778,
                11.111111111111,
                11.666666666667,
            ],
        ),
        (
            "movrms(col(A), 2)",
            [
                3.22748612184,
                4.479118216792,
                5.371219600798,
                6.004165220911,
                7.003570517957,
                8.720665112249,
                9.510520490488,
                9.8818014552,
                11.331372379372,
                12.083045973595,
                12.10371843691,
                12.449899597989,
            ],
        ),
    ];
    for (f, want) in cases {
        same(&run(f, &[("A", &X), ("W", &[1.0, 2.0, 3.0, 4.0])], 12), &want, 1e-9);
    }
    same(
        &run("movslope(col(A), col(B), 5)", &[("A", &X), ("B", &Y)], 12),
        &[
            NA,
            NA,
            1.219008264463,
            1.252808988764,
            0.875,
            0.631578947368,
            0.722222222222,
            0.808988764045,
            1.675675675676,
            1.5,
            NA,
            NA,
        ],
        1e-9,
    );
    // An even width is one more; without a width, the slope of all the data in the first row.
    same(
        &run("movslope(col(A), col(B), 4)", &[("A", &X), ("B", &Y)], 12),
        &run("movslope(col(A), col(B), 5)", &[("A", &X), ("B", &Y)], 12),
        0.0,
    );
    same(&run("movslope(col(A), col(B))", &[("A", &X), ("B", &Y)], 2), &[1.094416243655, NA], 1e-9);
}

#[test]
fn groups_and_order() {
    let a = [5.0, 1.0, NA, 3.0, 1.0, 9.0, 3.0];
    column("ave(col(A), 3)", &a, &[3.0, 13.0 / 3.0, 3.0, NA], 1e-12);
    column("ave(col(A), 3, 7)", &a, &[6.0, 13.0, 3.0], 1e-12);
    column("sort(col(A))", &a, &[1.0, 1.0, 3.0, 3.0, 5.0, 9.0, NA], 0.0);
    column("reverse(col(A))", &a, &[3.0, 9.0, 1.0, 3.0, NA, 1.0, 5.0], 0.0);
    column("dropNA(col(A))", &a, &[5.0, 1.0, 3.0, 1.0, 9.0, 3.0, NA], 0.0);
    column("unique(col(A))", &a, &[1.0, 3.0, 5.0, 9.0], 0.0);
    column("unique(col(A), 2)", &a, &[9.0, 5.0, 3.0, 1.0], 0.0);
    column("unique(col(A), 0, 1)", &a, &[5.0, 1.0, 9.0, 3.0], 0.0);
    column("unique(col(A), 0, 0, 2)", &a, &[1.0, 3.0, 5.0, 9.0], 0.0);
    column("mode(col(A))", &a, &[1.0], 0.0);
    column("list(3, col(A))", &a, &[4.0], 0.0);
    column("list(7, col(A))", &a, &[0.0], 0.0);
    // Not strictly monotonic.
    column("index(3, col(A))", &a, &[-2.0], 0.0);
    column("index(2.5, col(A))", &[9.0, 4.0, 2.0, 1.0], &[3.0], 0.0);
    column("derivative(col(A))", &[1.0, 4.0, 9.0, 16.0], &[3.0, 4.0, 6.0, 7.0], 1e-12);
    column("derivative(col(A), 2)", &[1.0, 4.0, 9.0, 16.0], &[1.0, 1.5, 1.5, 1.0], 1e-12);
    column("peaks(col(A), 1, 1)", &[0.0, 5.0, 0.0, 0.5, 0.0, 7.0, 7.0, 0.0], &[2.0, 6.0, NA], 0.0);
    column("firstpoint(col(A))", &a, &[5.0], 0.0);
    column("lastpoint(col(A))", &a, &[3.0], 0.0);
    column("average(col(A))", &a, &[22.0 / 6.0], 1e-12);
    column("stdev.s(col(A)) - sd(col(A))", &a, &[0.0], 0.0);
    column("StDev.P(col(A)) - stddevp(col(A))", &a, &[0.0], 0.0);
    column("treplace(col(A), 3, 99)", &[1.0, -5.0, 3.0, 4.0], &[1.0, 99.0, 3.0, 99.0], 0.0);
    // 1 less, 16 keep the sign, 32 the others missing.
    column("treplace(col(A), 3, 99, 49)", &[1.0, -5.0, 3.0, 4.0], &[99.0, -99.0, NA, NA], 0.0);
}

#[test]
fn interpolation_and_extrapolation() {
    let cols: [(&str, &[f64]); 3] = [("X", &[1.0, 2.0, 4.0]), ("Y", &[10.0, 20.0, 60.0]), ("Q", &[0.0, 1.5, 3.0, 5.0])];
    same(&run("interp(col(Q), col(X), col(Y))", &cols, 4), &[0.0, 15.0, 40.0, 80.0], 1e-12);
    same(&run("interp(col(Q), col(X), col(Y), 0, 1, 0, 1)", &cols, 4), &[NA, 15.0, 40.0, NA], 1e-12);
    same(&run("interp(col(Q), col(X), col(Y), 0, 1, 0, 2)", &cols, 4), &[10.0, 15.0, 40.0, 60.0], 1e-12);
}

#[test]
fn diff_paddings_and_rank_order() {
    let vd = [1.0, -2.0, 4.0, -3.0, 1.0, 2.0, 5.0, 3.0, -2.0, -1.0];
    let steps = [-3.0, 6.0, -7.0, 4.0, 1.0, 3.0, -2.0, -5.0, 1.0];
    let with = |head: &[f64], tail: &[f64]| [head, &steps, tail].concat();
    column("diff(col(A))", &vd, &with(&[], &[NA]), 0.0);
    column("diff(col(A), 0)", &vd, &with(&[], &[NA]), 0.0);
    column("diff(col(A), 1)", &vd, &with(&[], &[0.0]), 0.0);
    column("diff(col(A), 2)", &vd, &with(&[0.0], &[]), 0.0);
    column("diff(col(A), 3)", &vd, &with(&[0.0], &[-2.0]), 0.0);
    column("diff(col(A), 4)", &vd, &with(&[NA], &[]), 0.0);
    column("diff(col(A), col(A))", &vd, &[NA, NA], 0.0);
    column("rank(col(A), 1)", &[3.0, 1.0, 3.0, NA, 9.0], &[2.5, 4.0, 2.5, NA, 1.0], 0.0);
    column("rank(col(A), 0)", &[3.0, 1.0, 3.0, NA, 9.0], &[2.5, 1.0, 2.5, NA, 4.0], 0.0);
}

#[test]
fn count_options() {
    let a = [3.0, NA, 4.0, NA, 5.0];
    for (n, want) in [(0, 5.0), (1, 3.0), (2, 2.0), (3, 3.0), (4, -1.0), (9, -1.0)] {
        column(&format!("count(col(A), {n})"), &a, &[want], 0.0);
    }
}

#[test]
fn lookup_with_an_option() {
    let cols: [(&str, &[f64]); 3] = [("K", &[1.0, 3.0, 5.0]), ("V", &[10.0, 30.0, 50.0]), ("Q", &[2.6, 3.0, 0.0, 9.0])];
    let f = |option| run(&format!("lookup(col(Q), col(K), col(V), {option})"), &cols, 4);
    same(&f(0), &[10.0, 30.0, NA, 50.0], 0.0);
    same(&f(1), &[30.0, 30.0, 10.0, NA], 0.0);
    same(&f(2), &[30.0, 30.0, 10.0, 50.0], 0.0);
    assert!(
        Expr::parse("lookup(1, col(K), col(V), 3)")
            .unwrap()
            .eval(&SimpleHost::new().short("K", &[1.0]).short("V", &[1.0]))
            .is_err()
    );
}

#[test]
fn conditions_in_their_short_forms() {
    let a = [1.0, 2.0, NA, 2.0, 7.0];
    let b = [1.0, 5.0, 2.0, 2.0, 0.0];
    let cols: [(&str, &[f64]); 2] = [("A", &a), ("B", &b)];
    for (cond, want) in [
        (">1", 3.0),
        (">=2", 3.0),
        ("<2", 1.0),
        ("<=2", 3.0),
        ("=2", 2.0),
        ("==2", 2.0),
        ("2", 2.0),
        ("!=2", 2.0),
        ("<>2", 2.0),
        ("=B", 2.0),
        (">col(B)", 1.0),
        ("col(A)>1 && col(B)<5", 2.0),
        ("!(col(A)>1)", 1.0),
    ] {
        same(&run(&format!("countif(col(A), \"{cond}\")"), &cols, 1), &[want], 0.0);
    }
    // A range, and a result that is one number in every row.
    same(&run("sumif(col(A)[2:5], \">1\")", &cols, 3), &[11.0, 11.0, 11.0], 0.0);
    same(&run("col(A) - averageif(col(A), \">1\")", &cols, 1), &[1.0 - 11.0 / 3.0], 1e-12);
    same(&run("averageif(col(A), \">100\")", &cols, 1), &[NA], 0.0);
}

#[test]
fn a_condition_column_is_a_dependency() {
    let e = Expr::parse("countif(col(A), \"col(B)>0\")").unwrap();
    assert_eq!(e.columns().len(), 2, "{:?}", e.columns());
}

#[test]
fn refusals_say_why() {
    for (f, part) in [
        ("countif(col(A), col(B))", "condition in quotes"),
        ("countif(col(A), \"col(A)>\")", "in the condition"),
        ("correl(col(A), 3)", "needs a column"),
        ("skew(1)", "needs a column"),
    ] {
        let e = Expr::parse(f).unwrap_err();
        assert!(e.message().contains(part), "{f}: {}", e.message());
    }
}

#[test]
fn constant_data_has_no_rounding_noise() {
    let c = [0.1; 7];
    for f in ["skew(col(A))", "kurt(col(A))", "correl(col(A), col(A))", "slope(col(A), col(A))"] {
        column(f, &c, &[NA], 0.0);
    }
    column("ss(col(A))", &c, &[0.0], 0.0);
    // Shifted data keep their digits.
    let shifted: Vec<f64> = X.iter().map(|x| x + 1e9).collect();
    column("skew(col(A))", &shifted, &[-0.157729749327], 1e-6);
}

/// A column of values looked up is read once, not once per row (here 100 000 rows).
#[test]
fn a_column_of_values_is_looked_up_in_one_pass() {
    let n = 100_000;
    let x: Vec<f64> = (1..=n).map(f64::from).collect();
    let y: Vec<f64> = x.iter().map(|v| 2.0 * v + 1.0).collect();
    let cols: [(&str, &[f64]); 2] = [("X", &x), ("Y", &y)];
    let rows = n as usize;
    let start = std::time::Instant::now();
    for (f, want) in [
        ("index(col(X), col(X))", &x),
        ("list(col(Y), col(Y))", &x),
        ("table(col(X), col(Y), col(X))", &y),
        ("interp(col(X), col(X), col(Y))", &y),
        ("forecast(col(X), col(X), col(Y))", &y),
    ] {
        same(&run(f, &cols, rows), want, 1e-9);
    }
    assert!(start.elapsed().as_secs() < 60, "{:?}", start.elapsed());
    // Downwards, and values between the rows.
    let down = [30.0, 20.0, 10.0];
    let q = [25.0, 10.0, 35.0, NA, 5.0];
    for (ctrl, want) in [(1, [1.0, 3.0, NA, NA, 3.0]), (2, [2.0, 3.0, 1.0, NA, NA])] {
        same(&run(&format!("index(col(Q), col(D), {ctrl})"), &[("Q", &q), ("D", &down)], 5), &want, 0.0);
    }
    same(&run("list(col(Q), col(D))", &[("Q", &q), ("D", &down)], 5), &[0.0, 3.0, 0.0, 0.0, 0.0], 0.0);
}

/// A short condition goes on with `&&` and `||` as if the column stood before it.
#[test]
fn a_short_condition_goes_on_with_and_and_or() {
    let a = [1.0, 4.0, 6.0, 8.0, 12.0];
    let cols: [(&str, &[f64]); 1] = [("A", &a)];
    for (cond, want) in [(">5 && col(A)<10", 2.0), (">5 && col(A)<10 || col(A)==1", 3.0), ("<4 || col(A)>10", 2.0)] {
        same(&run(&format!("countif(col(A), \"{cond}\")"), &cols, 1), &[want], 0.0);
    }
    same(&run("sumif(col(A), \">5 && col(A)<10\")", &cols, 1), &[14.0], 0.0);
    // An empty or an unfinished comparison is refused, not taken as a text.
    // So is a mistyped one without any such sign: every number would compare as smaller than a text.
    let typos =
        [">men(col(A))", ">2,5", ">=2,5", "<2,5", ">mean(col(A)", ">(2+1", ">2*", ">2 + ", "> 5 6", "=St. John's"];
    for cond in [">", "=", ">5 && <10", ">5 &&", "=a&b"].into_iter().chain(typos) {
        for f in ["countif", "sumif", "averageif", "maxifs", "minifs"] {
            let formula = format!("{f}(col(A), \"{cond}\")");
            let e = Expr::parse(&formula).expect_err(&formula);
            assert!(e.message().contains("in the condition"), "{formula}: {}", e.message());
        }
    }
    // Plain words stay a text without quotes, and anything else is one in single quotes.
    for cond in ["=New York", "=caf\u{e9} no. 2_b", "='St. John's'", "='2,5'", "='men(x)'"] {
        let formula = format!("countif(col(A), \"{cond}\")");
        same(&run(&formula, &cols, 1), &[0.0], 0.0);
    }
}

/// `ss` with a reference that depends on `i`, the row of each element (the page's "function of i or x").
#[test]
fn ss_takes_a_reference_that_depends_on_the_row() {
    let a = [3.0, 5.0, 8.0];
    column("ss(col(A), 1 + 2*i)", &a, &[1.0, 1.0, 1.0], 0.0);
    // The rows of a range keep their own row numbers: (5-5)^2 + (8-7)^2.
    column("ss(col(A)[2:3], 1 + 2*i)", &a, &[1.0, 1.0], 0.0);
}

/// A calculation over columns ends at its last value, as a plain column does.
#[test]
fn a_calculation_ends_where_its_columns_end() {
    let c = [1.0, 2.0, 3.0, 4.0, NA, NA];
    column("sumproduct(col(A), col(A) + 1)", &c, &[40.0], 0.0);
    column("index(2, col(A) * 1)", &[1.0, 2.0, 3.0, NA], &[2.0], 0.0);
    // Unequal columns are still missing.
    let cols: [(&str, &[f64]); 2] = [("A", &[1.0, 2.0]), ("B", &[1.0, 2.0, 3.0])];
    same(&run("sumproduct(col(A), col(B))", &cols, 1), &[NA], 0.0);
}

/// The harmonic and geometric means follow the column statistics with a 0 and with a negative value.
#[test]
fn means_of_data_with_a_zero() {
    for f in ["harmean(col(A))", "geomean(col(A))"] {
        column(f, &[1.0, 0.0, 3.0, 5.0], &[0.0], 0.0);
        column(f, &[1.0, 0.0, -3.0], &[NA], 0.0);
    }
    column("geosd(col(A))", &[1.0, 0.0, 3.0], &[NA], 0.0);
}

#[test]
fn invalid_constant_options_say_why() {
    let host = SimpleHost::new().short("A", &[1.0, 2.0]);
    for (f, part) in [
        ("interp(col(A), col(A), col(A), 1)", "only linear interpolation"),
        ("percentile(col(A), 150)", "from 0 to 100"),
        ("median(col(A), 9)", "method of median"),
        ("median(col(A), 2.5)", "method of median"),
        ("diff(col(A), 9)", "n of diff"),
        ("diff(col(A), -1)", "n of diff"),
        ("rank(col(A), 9)", "order of rank"),
        ("lcl(col(A), 95)", "between 0 and 1"),
        ("index(1, col(A), 3)", "ctrl of index"),
        ("table(col(A), col(A), 1, 3)", "option of table"),
        ("interp(1, col(A), col(A), 0, 0, 0, 3)", "extrap of interp"),
        ("derivative(col(A), -1)", "order of derivative"),
        ("unique(col(A), 3)", "sort of unique"),
        ("unique(col(A), 1, 2)", "occurrence of unique"),
        ("unique(col(A), 1, 0, 3)", "sort2 of unique"),
        ("peaks(col(A), 0, 1)", "width of peaks"),
        ("treplace(col(A), 1, 2, 64)", "cnd of treplace"),
        ("ave(col(A), 0)", "group size of ave"),
        ("ave(col(A), 2, 9)", "statistic of ave"),
        ("movavg(col(A), -1, 0)", "rows before of movavg"),
        ("movavg(col(A), 1, -1)", "rows after of movavg"),
        ("movavg(col(A), 1, 0, 3)", "missing option"),
        ("movrms(col(A), -1)", "rows before of movrms"),
        ("movslope(col(A), col(A), 1)", "window of movslope"),
        ("movcoef(col(A), col(A), 1, 0, 3)", "missing option"),
        ("emovavg(col(A), 0)", "period of emovavg"),
        ("emovavg(col(A), 2, 2)", "method of emovavg"),
        ("mmovavg(col(A), 0)", "period of mmovavg"),
        ("tmovavg(col(A), 2, 3)", "missing option"),
    ] {
        let e = Expr::parse(f).unwrap().eval_rows(&host, 2).expect_err(f);
        assert!(e.message().contains(part), "{f}: {}", e.message());
    }
    // An option that comes from data is not refused (a recalculation would fail), and `count` gives -1 as Origin.
    column("median(col(A), count(col(A)) + 7)", &[1.0, 2.0], &[NA], 0.0);
    column("count(col(A), 9)", &[1.0, 2.0], &[-1.0], 0.0);
}

#[test]
fn a_perfect_correlation_is_exactly_one() {
    column("correl(col(A), 2 * col(A))", &[1.0, 2.0], &[1.0], 0.0);
    column("correl(col(A), -2 * col(A))", &[1.0, 2.0], &[-1.0], 0.0);
}

/// A value that depends on `i` does not copy and sort the columns again in every row.
#[test]
fn a_value_that_depends_on_the_row_is_quick() {
    let n = 100_000;
    let x: Vec<f64> = (1..=n).map(f64::from).collect();
    let cols: [(&str, &[f64]); 1] = [("X", &x)];
    let rows = n as usize;
    let start = std::time::Instant::now();
    for f in ["forecast(i, col(X), col(X))", "index(i, col(X))", "list(i, col(X))", "interp(i, col(X), col(X))"] {
        same(&run(f, &cols, rows), &x, 1e-9);
    }
    let percent = run("percentile(col(X), i / 1000)", &cols, rows);
    same(&percent[49_999..50_000], &[50_000.5], 1e-12);
    assert!(start.elapsed().as_secs() < 60, "{:?}", start.elapsed());
}
