use crate::{ColumnRef, Expr, Host, SimpleHost};

fn ev(src: &str) -> f64 {
    Expr::parse(src)
        .unwrap_or_else(|e| panic!("{src}: {e}"))
        .eval(&SimpleHost::new())
        .unwrap_or_else(|e| panic!("{src}: {e}"))
}

fn near(src: &str, want: f64) {
    let got = ev(src);
    assert!((got - want).abs() <= 1e-12 * want.abs().max(1.0), "{src} = {got}, want {want}");
}

fn err(src: &str) -> crate::ExprError {
    match Expr::parse(src) {
        Err(e) => e,
        Ok(e) => e.eval(&SimpleHost::new()).expect_err(src),
    }
}

#[test]
fn numbers() {
    assert_eq!(ev("42"), 42.0);
    assert_eq!(ev(".5"), 0.5);
    assert_eq!(ev("5."), 5.0);
    assert_eq!(ev("1e-3"), 0.001);
    assert_eq!(ev("2.5E+2"), 250.0);
}

#[test]
fn precedence_and_associativity() {
    assert_eq!(ev("1+2*3"), 7.0);
    assert_eq!(ev("(1+2)*3"), 9.0);
    assert_eq!(ev("10-4-3"), 3.0);
    assert_eq!(ev("100/10/5"), 2.0);
    // Origin: `^` groups from the left.
    assert_eq!(ev("2^3^2"), 64.0);
    assert_eq!(ev("2^-2^2"), 0.0625);
    assert_eq!(ev("-2^2"), -4.0);
    assert_eq!(ev("(-2)^2"), 4.0);
    assert_eq!(ev("2^-1"), 0.5);
    assert_eq!(ev("2*3^2"), 18.0);
    assert_eq!(ev("7 % 4"), 3.0);
    assert_eq!(ev("--3"), 3.0);
    assert_eq!(ev("1 - -1"), 2.0);
    // Comparison binds looser than arithmetic, && looser than comparison, || loosest.
    assert_eq!(ev("1+1 == 2"), 1.0);
    assert_eq!(ev("1 < 2 && 2 < 3"), 1.0);
    assert_eq!(ev("1 || 0 && 0"), 1.0);
    assert_eq!(ev("!0 + 1"), 2.0);
    assert_eq!(ev("!(0 + 1)"), 0.0);
}

#[test]
fn comparisons_and_logic() {
    assert_eq!(ev("2 < 3"), 1.0);
    assert_eq!(ev("3 <= 3"), 1.0);
    assert_eq!(ev("3 > 3"), 0.0);
    assert_eq!(ev("3 >= 4"), 0.0);
    assert_eq!(ev("3 == 3"), 1.0);
    assert_eq!(ev("3 != 3"), 0.0);
    assert_eq!(ev("1 && 0"), 0.0);
    assert_eq!(ev("0 || 2"), 1.0);
    assert_eq!(ev("!5"), 0.0);
}

#[test]
fn conditional() {
    assert_eq!(ev("1 ? 10 : 20"), 10.0);
    assert_eq!(ev("0 ? 10 : 20"), 20.0);
    // Right associative: a ? b : c ? d : e
    assert_eq!(ev("0 ? 1 : 0 ? 2 : 3"), 3.0);
    assert_eq!(ev("1 ? 0 ? 1 : 2 : 3"), 2.0);
    assert_eq!(ev("2 > 1 ? 5 : 6"), 5.0);
    assert!(err("1 ? 2").position().is_some());
}

#[test]
fn constants_and_case() {
    near("pi", std::f64::consts::PI);
    near("PI*2", 2.0 * std::f64::consts::PI);
    near("e", std::f64::consts::E);
    near("E^2", std::f64::consts::E * std::f64::consts::E);
    near("SIN(0.5)+Sin(0.5)", 2.0 * 0.5f64.sin());
    assert_eq!(Expr::parse("pi*e").unwrap().variables(), Vec::<String>::new());
}

#[test]
fn functions() {
    assert_eq!(ev("abs(-2.5)"), 2.5);
    assert_eq!(ev("sqrt(81)"), 9.0);
    near("exp(1.5)", 1.5f64.exp());
    near("ln(7)", 7f64.ln());
    assert_eq!(ev("log(1000)"), 3.0);
    assert_eq!(ev("log10(100)"), 2.0);
    assert_eq!(ev("log2(8)"), 3.0);
    near("atan2(1, 2)", 1f64.atan2(2.0));
    near("tanh(0.3)", 0.3f64.tanh());
    near("asin(0.5)", 0.5f64.asin());
    assert_eq!(ev("int(-2.7)"), -2.0);
    assert_eq!(ev("int(2.7)"), 2.0);
    assert_eq!(ev("nint(2.5)"), 3.0);
    assert_eq!(ev("round(2.4)"), 2.0);
    near("round(1.2345, 2)", 1.23);
    assert_eq!(ev("floor(-1.5)"), -2.0);
    assert_eq!(ev("ceil(-1.5)"), -1.0);
    assert_eq!(ev("mod(7, 3)"), 1.0);
    assert_eq!(ev("mod(-7, 3)"), -1.0);
    assert_eq!(ev("sign(-9)"), -1.0);
    assert_eq!(ev("sign(0)"), 0.0);
    assert_eq!(ev("min(4, 2, 8)"), 2.0);
    assert_eq!(ev("max(4, 2, 8)"), 8.0);
    assert_eq!(ev("pow(2, 10)"), 1024.0);
    assert_eq!(ev("ifelse(1 > 2, 7, 8)"), 8.0);
    near("erf(0.7)", 0.677_801_193_837_418_5);
    near("erfc(0.7)", 1.0 - 0.677_801_193_837_418_5);
    near("gamma(6)", 120.0);
    near("gamma(0.5)", std::f64::consts::PI.sqrt());
}

#[test]
fn missing_values_propagate() {
    assert!(ev("na()").is_nan());
    assert!(ev("na() + 1").is_nan());
    assert!(ev("sin(na())").is_nan());
    assert!(ev("max(1, na())").is_nan());
    assert!(ev("1/0").is_nan());
    assert!(ev("sqrt(-1)").is_nan());
    assert!(ev("ln(0)").is_nan());
    assert!(ev("0^-1").is_nan());
    assert!(ev("mod(5, 0)").is_nan());
    assert_eq!(ev("isna(1/0)"), 1.0);
    assert_eq!(ev("isna(2)"), 0.0);
    // The documented way to find gaps.
    assert_eq!(ev("(1/0) == (1/0)"), 1.0);
    assert_eq!(ev("(1/0) == 1"), 0.0);
    assert_eq!(ev("(1/0) != 1"), 1.0);
    // Ordered comparisons read missing as Origin 2016's stored missing number, -1.23456789e-300 (T685, measured
    // with a missing cell: < 1, < 0 and > -5 are true, >= 0 and > 0 false); logic treats missing as false and a
    // missing condition takes the else branch.
    assert_eq!(ev("(1/0) < 1"), 1.0);
    assert_eq!(ev("(1/0) < 0"), 1.0);
    assert_eq!(ev("(1/0) > -5"), 1.0);
    assert_eq!(ev("(1/0) >= 0"), 0.0);
    assert_eq!(ev("(1/0) > 0"), 0.0);
    assert_eq!(ev("(1/0) <= (1/0)"), 1.0);
    assert_eq!(ev("(1/0) < -1e-300"), 1.0);
    assert_eq!(ev("(1/0) > -1e-300"), 0.0);
    assert_eq!(ev("(1/0) == -1.23456789e-300"), 1.0);
    assert_eq!(ev("(1/0) && 1"), 0.0);
    assert_eq!(ev("!(1/0)"), 1.0);
    assert_eq!(ev("(1/0) ? 1 : 2"), 2.0);
    // IEEE pow gives 1 for x^0 and 1^x even when x is missing; formulas must not fill gaps.
    assert!(ev("na()^0").is_nan());
    assert!(ev("1^na()").is_nan());
    assert!(ev("pow(na(), 0)").is_nan());
    assert!(ev("round(2.5, na())").is_nan());
    assert_eq!(ev("round(2.345, 1/0 == 1/0)"), 2.3);
    // Origin 2016 keeps no infinite value (T685): these are missing cells there.
    for f in ["exp(1000)", "-exp(1000)", "2^1024", "1e300*1e300", "exp(1000)*0", "1/(1e300*1e300)", "sinh(1000)"] {
        assert!(ev(f).is_nan(), "{f}");
    }
    assert_eq!(ev("exp(-1000)"), 0.0);
    assert_eq!(ev("1e300*1e6"), 1e306);
    assert!(ev("asin(3)").is_nan() && ev("(-8)^(1/3)").is_nan());
}

#[test]
fn a_fitting_function_has_zero_to_the_zero_equal_to_one() {
    // Origin compiles its fitting functions, and there 0^0 is 1 (nlf_Weibull3 at w2 = 1 is exp(-x)); a worksheet
    // formula still gives missing (T685).
    struct Fit;
    impl Host for Fit {
        fn variable(&self, name: &str) -> Option<f64> {
            (name == "z").then_some(0.0)
        }
        fn cell(&self, _col: &ColumnRef, _row: usize) -> Option<f64> {
            None
        }
        fn fitting_power(&self) -> bool {
            true
        }
    }
    let fit = |src: &str| Expr::parse(src).unwrap().eval(&Fit).unwrap();
    for src in ["0^0", "z^z", "pow(0, 0)", "pow(z, 0)", "(z^0)*1"] {
        assert_eq!(fit(src), 1.0, "{src}");
        assert!(ev(&src.replace('z', "0")).is_nan(), "{src} in a worksheet formula");
    }
    // Only 0^0 changes: zero to a negative power, a missing operand and overflow are still missing.
    for src in ["0^-1", "pow(0, -2)", "na()^0", "2^1024"] {
        assert!(fit(src).is_nan(), "{src}");
    }
    assert_eq!(fit("2^3"), 8.0);
    assert_eq!(fit("pow(2, 0.5)"), 2f64.sqrt());
    assert_eq!(fit("atan2(1, 1)"), ev("atan2(1, 1)"));
}

#[test]
fn statistics_of_infinite_data_are_not_zero() {
    let a = [1.0, f64::INFINITY, 3.0];
    let host = SimpleHost::new().short("A", &a);
    let e = |s: &str| Expr::parse(s).unwrap().eval(&host).unwrap();
    assert!(e("sd(col(A))").is_nan(), "the spread of data with infinity is undefined");
    assert!(e("var(col(A))").is_nan());
    // Origin keeps no infinite value (T685): the total is missing, and so are statistics that overflow.
    assert!(e("total(col(A))").is_nan());
    let big = SimpleHost::new().short("B", &[1e200, -1e200]).short("C", &[1e308, 1.5e308]).short("D", &[-1e308, 1e308]);
    let e = |s: &str| Expr::parse(s).unwrap().eval(&big).unwrap();
    assert!(e("var(col(B))").is_nan() && e("sd(col(B))").is_nan() && e("median(col(C))").is_nan());
    let rows = |s: &str| Expr::parse(s).unwrap().eval_rows(&big, 2).unwrap();
    assert!(rows("cumsum(col(C))")[1].is_nan() && rows("diff(col(D))")[0].is_nan());
    assert_eq!(Expr::parse("count(col(A))").unwrap().eval(&host).unwrap(), 3.0);
}

/// The longest accepted formulas must parse and evaluate on a small stack. A review found that an
/// unoptimised build overflowed the 1 MB Windows main thread at about 200 terms before the stack
/// was grown on demand. This workspace's test profile optimises a little, so the test uses a
/// 256 KiB thread instead: without the stack growth it overflows there (checked on 2026-11-11).
#[test]
fn longest_accepted_formulas_run_on_a_small_stack() {
    let run = std::thread::Builder::new()
        .stack_size(256 * 1024)
        .spawn(|| {
            let a = [2.0, 3.0];
            let host = SimpleHost::new().short("A", &a);
            let chain = format!("0{}", "+col(A)".repeat(900));
            let v = Expr::parse(&chain).unwrap().eval_rows(&host, 2).unwrap();
            assert_eq!(v, [1800.0, 2700.0]);
            let nested = format!("{}col(A){}", "abs(".repeat(63), ")".repeat(63));
            let v = Expr::parse(&nested).unwrap().eval_rows(&host, 2).unwrap();
            assert_eq!(v, [2.0, 3.0]);
        })
        .unwrap();
    run.join().expect("no stack overflow");
}

#[test]
fn before_formula_scripts_define_names_for_the_formula() {
    // T307: each name stands for its expression, in the formula and in later statements.
    let host = SimpleHost::from_vars([("x", 3.0)]);
    let e = Expr::parse_with_script("double k = 2; m = k*10\n// a comment\nint n = m + 1;", "x*k + n").unwrap();
    assert_eq!(e.eval(&host).unwrap(), 3.0 * 2.0 + 21.0);
    assert_eq!(e.variables(), ["x"], "only the formula's own free names are left");
    assert_eq!(e.source(), "x*k + n");
    // A later statement may redefine a name; comparisons are not assignments.
    let e = Expr::parse_with_script("k = 1; k = k + 1; t = (k == 2)", "t").unwrap();
    assert_eq!(e.eval(&host).unwrap(), 1.0);
    // An empty script is the formula alone.
    assert_eq!(Expr::parse_with_script("", "x+1").unwrap().eval(&host).unwrap(), 4.0);
    for bad in ["mean(col(B))", "2k = 3", "k = (1"] {
        let err = Expr::parse_with_script(bad, "x").unwrap_err();
        assert!(err.to_string().contains("before-formula script"), "{bad}: {err}");
    }
}

#[test]
fn variables_and_hosts() {
    let host = SimpleHost::from_vars([("A", 2.0), ("t", 4.0)]);
    let e = Expr::parse("A*exp(-x/t) + y0").unwrap();
    assert_eq!(e.variables(), ["A", "x", "t", "y0"]);
    let e = Expr::parse("A*t").unwrap();
    assert_eq!(e.eval(&host).unwrap(), 8.0);
    // Case matters for variables.
    let e = Expr::parse("a").unwrap();
    let er = e.eval(&host).unwrap_err();
    assert_eq!(er.position(), Some(0));
    assert!(er.to_string().contains("unknown variable 'a'"), "{er}");
    // `i` is the 1-based row number unless the host defines it.
    let e = Expr::parse("i").unwrap();
    assert_eq!(e.eval(&SimpleHost::new().at_row(4)).unwrap(), 5.0);
    assert_eq!(e.eval(&SimpleHost::new().var("i", 9.0)).unwrap(), 9.0);
}

#[test]
fn column_references() {
    let a = [1.0, 2.0, 4.0, f64::NAN, 8.0];
    let b = [10.0, 20.0, 30.0];
    let host = SimpleHost::new().short("A", &a).short("B", &b).long("Long Name", &b).column(ColumnRef::Index(1), &a);
    let rows = |s: &str, n: usize| Expr::parse(s).unwrap().eval_rows(&host, n).unwrap();
    assert_eq!(rows("col(A)*2", 3), [2.0, 4.0, 8.0]);
    assert_eq!(rows("col(a)+0", 2), [1.0, 2.0]);
    assert_eq!(rows("col(\"Long Name\")", 3), b);
    assert_eq!(rows("col(1)+wcol(1)", 3), [2.0, 4.0, 8.0]);
    assert_eq!(rows("col(A) + col(B)", 3), [11.0, 22.0, 34.0]);
    // Past the end of a shorter column gives missing.
    let r = rows("col(B)", 5);
    assert_eq!(&r[..3], &b);
    assert!(r[3].is_nan() && r[4].is_nan());
    // Stored missing values propagate.
    assert!(rows("col(A)*2", 5)[3].is_nan());
}

#[test]
fn column_subscripts() {
    let a = [1.0, 2.0, 4.0, 8.0];
    let host = SimpleHost::new().short("A", &a);
    let rows = |s: &str| Expr::parse(s).unwrap().eval_rows(&host, 4).unwrap();
    let prev = rows("col(A)[i-1]");
    assert!(prev[0].is_nan());
    assert_eq!(&prev[1..], &[1.0, 2.0, 4.0]);
    assert_eq!(rows("col(A)[i]"), a);
    assert_eq!(rows("col(A)[2]"), [2.0; 4]);
    let next = rows("col(A)[i+1] - col(A)");
    assert_eq!(&next[..3], &[1.0, 2.0, 4.0]);
    assert!(next[3].is_nan());
    assert!(rows("col(A)[0]").iter().all(|x| x.is_nan()));
    assert!(rows("col(A)[99]").iter().all(|x| x.is_nan()));
    assert_eq!(rows("col(A)[i>1 ? i-1 : 1]"), [1.0, 1.0, 2.0, 4.0]);
}

#[test]
fn statistics_over_columns_and_ranges() {
    let a = [1.0, 2.0, f64::NAN, 5.0];
    let host = SimpleHost::new().short("A", &a);
    let one = |s: &str| Expr::parse(s).unwrap().eval(&host).unwrap();
    // Origin: `sum` is the running sum (row 1 holds A[1]), `count` counts the missing cell too.
    assert_eq!(one("sum(col(A))"), 1.0);
    assert_eq!(one("total(col(A))"), 8.0);
    assert_eq!(one("count(col(A))"), 4.0);
    near_eq(one("mean(col(A))"), 8.0 / 3.0);
    assert_eq!(one("min(col(A))"), 1.0);
    assert_eq!(one("max(col(A))"), 5.0);
    assert_eq!(one("median(col(A))"), 2.0);
    assert_eq!(one("mean(col(A)[1:2])"), 1.5);
    assert_eq!(one("total(col(A)[2:99])"), 7.0);
    assert!(one("mean(col(A)[3:3])").is_nan());
    near_eq(one("sd(col(A)[1:2])"), 0.5f64.sqrt());
    // The documented gap-filling formula.
    let rows = Expr::parse("col(A)==1/0 ? mean(col(A)) : col(A)").unwrap().eval_rows(&host, 4).unwrap();
    near_eq(rows[2], 8.0 / 3.0);
    assert_eq!(rows[3], 5.0);
    // A moving window: the bounds depend on the row.
    let m = Expr::parse("mean(col(A)[i-1:i+1])").unwrap().eval_rows(&host, 2).unwrap();
    assert_eq!(m, [1.5, 1.5]);
    // Baseline subtraction, as in the owner's examples.
    let d = Expr::parse("col(A) - mean(col(A)[1:2])").unwrap().eval_rows(&host, 2).unwrap();
    assert_eq!(d, [-0.5, 0.5]);
    // The scalar min/max with one non-column argument is that argument.
    assert_eq!(ev("min(3)"), 3.0);
}

fn near_eq(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-12, "{a} vs {b}");
}

/// A host with no slices, so every access goes through `cell`.
struct CellHost(Vec<f64>);

impl Host for CellHost {
    fn variable(&self, name: &str) -> Option<f64> {
        (name == "k").then_some(10.0)
    }
    fn cell(&self, col: &ColumnRef, row: usize) -> Option<f64> {
        matches!(col, ColumnRef::Short(s) if s == "A").then(|| self.0.get(row).copied()).flatten()
    }
    fn has_column(&self, col: &ColumnRef) -> bool {
        matches!(col, ColumnRef::Short(s) if s == "A")
    }
}

#[test]
fn host_without_slices() {
    let h = CellHost(vec![1.0, 2.0, 3.0]);
    let e = Expr::parse("col(A)*k + col(A)[i-1]").unwrap();
    let v = e.eval_rows(&h, 3).unwrap();
    assert!(v[0].is_nan());
    assert_eq!(&v[1..], &[21.0, 32.0]);
    let m = Expr::parse("mean(col(A)[i:3])").unwrap().eval_rows(&h, 3).unwrap();
    assert_eq!(m, [2.0, 2.5, 3.0]);
    assert_eq!(Expr::parse("total(col(A))").unwrap().eval(&h).unwrap(), 6.0);
}

#[test]
fn dependencies() {
    let e = Expr::parse("col(B)*k + col(\"Long\")[i-1] - wcol(3) + col(b) + col(B)").unwrap();
    assert_eq!(
        e.columns(),
        [
            ColumnRef::Short("B".into()),
            ColumnRef::Long("Long".into()),
            ColumnRef::Index(3),
            ColumnRef::Short("b".into()),
        ]
    );
    assert_eq!(e.variables(), ["k", "i"]);
    assert_eq!(e.source(), "col(B)*k + col(\"Long\")[i-1] - wcol(3) + col(b) + col(B)");
}

#[test]
fn error_messages_and_positions() {
    let cases: &[(&str, usize, &str)] = &[
        ("1 + foo(2)", 4, "unknown function 'foo'"),
        ("sin(1, 2)", 0, "function 'sin' takes 1 argument, but 2 were given"),
        ("atan2(1)", 0, "takes 2 arguments, but 1 was given"),
        ("na(1)", 0, "takes no arguments"),
        ("1 + * 2", 4, "expected a value"),
        ("1 +", 3, "unexpected end of expression"),
        ("(1 + 2", 6, "expected ')'"),
        ("1 + 2)", 5, "unmatched ')'"),
        ("1 2", 2, "found a number"),
        ("", 0, "empty"),
        ("   ", 0, "empty"),
        ("1 = 2", 2, "single '='"),
        ("1 & 2", 2, "'&' must be doubled"),
        ("2 $ 3", 2, "found '$'"),
        ("col(\"abc", 4, "missing its closing"),
        ("col(2.5)", 4, "whole number"),
        ("col()", 4, "expected a column name"),
        ("col(A", 5, "expected ')'"),
        ("(1+2)[1]", 5, "only a column reference"),
        ("col(A)[1", 8, "expected ']'"),
        ("sum(3)", 0, "needs a column"),
        ("1e999", 0, "too large"),
        ("\"text\"[1]", 6, "only a column reference"),
        ("1 ? 2 3", 6, "expected ':'"),
    ];
    for (src, pos, text) in cases {
        let e = Expr::parse(src).expect_err(src);
        assert_eq!(e.position(), Some(*pos), "{src}: {e}");
        assert!(e.to_string().contains(text), "{src}: {e}");
        assert!(e.to_string().ends_with(&format!("at position {pos}")), "{src}: {e}");
        // The place is named once only.
        assert_eq!(e.to_string().matches("position").count(), 1, "{src}: {e}");
        assert!(!e.message().contains("position"), "{src}: {e}");
    }
}

#[test]
fn evaluation_errors() {
    let e = err("1 + x*2");
    assert_eq!(e.position(), Some(4));
    assert!(e.to_string().contains("unknown variable 'x'"));
    let e = err("2*col(Q)");
    assert_eq!(e.position(), Some(2));
    assert!(e.to_string().contains("unknown column col(Q)"), "{e}");
    let e = err("1 + mean(col(Q)[1:3])");
    assert!(e.to_string().contains("unknown column"), "{e}");
    let e = Expr::parse("col(A)[1:3] + 1").unwrap();
    let e = e.eval(&SimpleHost::new().short("A", &[1.0])).unwrap_err();
    assert_eq!(e.position(), Some(6));
    assert!(e.to_string().contains("statistics function"), "{e}");
}

#[test]
fn garbage_and_deep_input_never_panic() {
    let mut inputs: Vec<String> = vec![
        "(".repeat(100_000),
        ")".repeat(1000),
        "-".repeat(100_000),
        "!".repeat(100_000),
        "1+".repeat(100_000),
        "2^".repeat(100_000),
        "a?".repeat(50_000),
        "f(".repeat(50_000),
        "col(A)[".repeat(10_000),
        format!("{}1{}", "(".repeat(5000), ")".repeat(5000)),
        format!("{}1", "-(".repeat(5000)),
        "1".repeat(100_000),
        "\"".to_string(),
        "col(\"".to_string(),
        "é€😀 + 1".to_string(),
        "x\u{0}y".to_string(),
        "1e".to_string(),
        "1e+".to_string(),
        ".".to_string(),
        "..5".to_string(),
        "[]:?,".to_string(),
        "col(99999999999999999999)".to_string(),
        "col(-1)".to_string(),
        "1 +\u{a0}\u{2003}2".to_string(),
    ];
    // Deterministic pseudo-random soup of tokens and bytes.
    let atoms = [
        "(", ")", "[", "]", ":", "?", ",", "+", "-", "*", "/", "^", "%", "<", ">", "=", "!", "&", "|", "1", "2.5",
        ".5", "e", "pi", "i", "x", "col(", "wcol(", "sin(", "max(", "mean(", "\"", "é", " ", "1e3", "A", "if(", "na(",
    ];
    let mut seed = 0x2545_f491_4f6c_dd1du64;
    for _ in 0..3000 {
        let mut s = String::new();
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        let len = 1 + (seed % 24) as usize;
        for _ in 0..len {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            s.push_str(atoms[(seed % atoms.len() as u64) as usize]);
        }
        inputs.push(s);
    }
    let data = [1.0, 2.0, 3.0];
    let host = SimpleHost::new().short("A", &data).var("x", 1.5);
    for src in &inputs {
        if let Ok(e) = Expr::parse(src) {
            let _ = e.variables();
            let _ = e.columns();
            let _ = e.eval_rows(&host, 3);
        }
    }
    // Deeply nested but valid-looking input is rejected with an error, not a crash.
    let e = Expr::parse(&format!("{}1{}", "(".repeat(5000), ")".repeat(5000))).unwrap_err();
    assert!(e.to_string().contains("too deeply"), "{e}");
    // A long flat sum is fine up to the node-depth limit.
    assert!(Expr::parse(&vec!["1"; 500].join("+")).is_ok());
}

#[test]
fn million_rows() {
    let n = 1_000_000;
    let a: Vec<f64> = (0..n).map(|k| k as f64).collect();
    let host = SimpleHost::new().short("A", &a).var("k", 0.5);
    let e = Expr::parse("col(A)*2 + k - i").unwrap();
    let v = e.eval_rows(&host, n).unwrap();
    assert_eq!(v.len(), n);
    assert_eq!(v[0], 0.0 + 0.5 - 1.0);
    assert_eq!(v[n - 1], 2.0 * (n - 1) as f64 + 0.5 - n as f64);
}

#[test]
fn eval_rows_zero_and_empty_columns() {
    let host = SimpleHost::new().short("A", &[]);
    let e = Expr::parse("col(A)+1").unwrap();
    assert!(e.eval_rows(&host, 0).unwrap().is_empty());
    assert!(e.eval_rows(&host, 2).unwrap().iter().all(|x| x.is_nan()));
}

// ---------------------------------------------------------------------------------------------
// Functions added for T08. Numbers marked "Origin" were measured with
// tools/origin-ref/run-labtalk-lines.ps1 (raw output in re-workspace/scratch/expr-funcs/, local
// only: g1e, g2, g3, g4). Origin has no cumsum/shift/rank/sem formula functions (the
// formula comes out empty); those follow the choices in docs/spec/expression-language.md and
// are "not checked against Origin".
// ---------------------------------------------------------------------------------------------

/// The Origin probe column: 3 1 4 1 5 (missing) 9 2 6.
const PROBE: [f64; 9] = [3.0, 1.0, 4.0, 1.0, 5.0, f64::NAN, 9.0, 2.0, 6.0];
const NAN: f64 = f64::NAN;

fn rows(src: &str) -> Vec<f64> {
    let host = SimpleHost::new().short("A", &PROBE).column(ColumnRef::Index(1), &PROBE);
    Expr::parse(src).unwrap_or_else(|e| panic!("{src}: {e}")).eval_rows(&host, PROBE.len()).unwrap()
}

fn same(got: &[f64], want: &[f64]) {
    assert_eq!(got.len(), want.len(), "{got:?}");
    for (k, (g, w)) in got.iter().zip(want).enumerate() {
        let ok = (g.is_nan() && w.is_nan()) || (g - w).abs() <= 1e-12 * w.abs().max(1.0);
        assert!(ok, "row {}: {g} vs {w} (all: {got:?})", k + 1);
    }
}

fn first(src: &str) -> f64 {
    rows(src)[0]
}

#[test]
fn stddevp_and_sem() {
    // Origin: stddevp 2.5708704751503917 and stddev 2.7483761439387129 (n = 8, one missing).
    assert!((first("stddevp(col(A))") - 2.570_870_475_150_391_7).abs() < 1e-12);
    assert!((first("stddev(col(A))") - 2.748_376_143_938_713).abs() < 1e-12);
    // sem is not an Origin formula function (not checked against Origin): sd / sqrt(n).
    assert!((first("sem(col(A))") - 2.748_376_143_938_713 / 8f64.sqrt()).abs() < 1e-12);
    assert!(first("sem(col(A)[1:1])").is_nan());
    assert_eq!(first("stddevp(col(A)[1:1])"), 0.0);
}

#[test]
fn sum_is_the_running_sum_and_count_counts_missing_cells_as_in_origin() {
    // Origin (probes a1, a2, a3 in re-workspace/scratch/expr-funcs2/): `sum(col(A))` in a column
    // formula is the running sum, missing where the input is missing; `total` is the total.
    let run = [3.0, 4.0, 8.0, 9.0, 14.0, NAN, 23.0, 25.0, 31.0];
    same(&rows("sum(col(A))"), &run);
    // A range: the running sum inside it from row 1 (Origin: 5 . 14 for [5:7]).
    same(&rows("sum(col(A)[5:7])")[..4], &[5.0, NAN, 14.0, NAN]);
    // Scalars measured: total 31, mean 3.875, max 9, min 1, count 9 (the missing cell counts).
    assert_eq!(first("total(col(A))"), 31.0);
    assert_eq!(first("mean(col(A))"), 3.875);
    assert_eq!(first("max(col(A))"), 9.0);
    assert_eq!(first("min(col(A))"), 1.0);
    assert_eq!(first("count(col(A))"), 9.0);
    assert_eq!(first("count(col(A)[5:7])"), 3.0);
    assert_eq!(first("count(col(A)[0:3])"), 3.0);
    assert_eq!(first("count(col(A)[3:2])"), 0.0);
    assert_eq!(first("total(col(A)[3:2])"), 0.0);
}

#[test]
fn count_stops_at_the_last_value_of_the_column() {
    // Origin: with A = . 1 4 1 5 . 9 2 . (trailing missing not stored) count(col(A)[1:20]) is 8.
    let a = [NAN, 1.0, 4.0, 1.0, 5.0, NAN, 9.0, 2.0, NAN, NAN];
    let host = SimpleHost::new().short("A", &a);
    let one = |s: &str| Expr::parse(s).unwrap().eval(&host).unwrap();
    assert_eq!(one("count(col(A))"), 8.0);
    assert_eq!(one("count(col(A)[1:20])"), 8.0);
    assert_eq!(one("count(col(A)[2:6])"), 5.0);
}

#[test]
fn cumsum_matches_origin_sum_of_a_column() {
    // Origin evaluates `sum(col(A))` in a column formula as the running sum, skipping the
    // missing row and leaving it missing: 3 4 8 9 14 . 23 25 31.
    let want = [3.0, 4.0, 8.0, 9.0, 14.0, NAN, 23.0, 25.0, 31.0];
    same(&rows("cumsum(col(A))"), &want);
    // A row range gives the running sum within the range, from row 1 (Origin: 1 5 6).
    same(&rows("cumsum(col(A)[2:4])"), &[1.0, 5.0, 6.0, NAN, NAN, NAN, NAN, NAN, NAN]);
}

#[test]
fn diff_is_a_forward_difference_with_the_missing_value_last() {
    // Origin: -2 3 -3 4 . . -7 4 . (row i is A[i+1] - A[i]; missing inputs spread to both rows).
    same(&rows("diff(col(A))"), &[-2.0, 3.0, -3.0, 4.0, NAN, NAN, -7.0, 4.0, NAN]);
}

#[test]
fn shift_and_rank() {
    // Not checked against Origin (no such formula function in 2016).
    same(&rows("shift(col(A),1)"), &[NAN, 3.0, 1.0, 4.0, 1.0, 5.0, NAN, 9.0, 2.0]);
    same(&rows("shift(col(A),-2)"), &[4.0, 1.0, 5.0, NAN, 9.0, 2.0, 6.0, NAN, NAN]);
    same(&rows("shift(col(A),0)"), &PROBE);
}

#[test]
fn rank_orders_ascending() {
    same(&rows("rank(col(A))"), &[4.0, 1.5, 5.0, 1.5, 6.0, NAN, 8.0, 3.0, 7.0]);
}

#[test]
fn vector_functions_need_a_column() {
    assert!(Expr::parse("cumsum(3)").is_err());
    // Origin takes a calculation over a column too, but its `diff` reads only the column at the far left
    // of the arithmetic (measured: `diff(col(A)*2)` is `diff(col(A))`, `diff(2*col(A))` is empty).
    same(&rows("diff(col(A)*2)")[..4], &[-2.0, 3.0, -3.0, 4.0]);
    assert!(rows("diff(2*col(A))").iter().all(|v| v.is_nan()));
    same(&[rows("total(col(A)*2)")[0], rows("count(col(A)+col(A))")[0]], &[62.0, 9.0]);
    assert!(Expr::parse("total(col(A)[1]*2)").unwrap().eval_rows(&SimpleHost::new().short("A", &PROBE), 1).is_err());
    assert!(Expr::parse("shift(col(A))").is_err());
    assert!(Expr::parse("lookup(1, 2, col(A))").is_err());
}

#[test]
fn fact_truncates_and_overflows_to_missing() {
    // Origin: fact(1.5)=1, fact(0.5)=1, fact(2.5)=2, fact(4.5)=24, fact(0)=1, fact(-1) missing,
    // fact of a missing value = 1, fact(-0.5) = 1,
    // fact(20) = 2.43290200817664E18, fact(170) = 7.257415615308004E306, fact(171) missing.
    same(&rows("fact(col(A)/2)"), &[1.0, 1.0, 2.0, 1.0, 2.0, 1.0, 24.0, 1.0, 6.0]);
    same(&[ev("fact(0)"), ev("fact(20)"), ev("fact(170)")], &[1.0, 2.432_902_008_176_64e18, 7.257_415_615_308_004e306]);
    assert!(ev("fact(-1)").is_nan());
    assert!(ev("fact(171)").is_nan());
    assert_eq!(ev("fact(na())"), 1.0);
    assert_eq!(ev("fact(-0.5)"), 1.0);
}

#[test]
fn dates_match_origin_numbers() {
    // Origin: date(2020,1,1) = 2458849, date(1900,1,1) = 2415020, time(12,30,0) = 0.52083333333333337,
    // time(25,0,0) = 1.0416666666666667 (not wrapped), year/month/day of 2021-03-15 06:00 = 2021 3 15,
    // weekday of Sunday 2021-03-14 = 0, of Monday 2021-03-15 = 1, of Wednesday 2020-01-01 = 3.
    assert_eq!(ev("date(2020,1,1)"), 2_458_849.0);
    assert_eq!(ev("date(1900,1,1)"), 2_415_020.0);
    assert_eq!(ev("date(1970,1,1)"), 2_440_587.0);
    near("time(12,30,0)", 0.520_833_333_333_333_4);
    near("time(25,0,0)", 1.041_666_666_666_666_7);
    assert_eq!(ev("year(date(2021,3,15)+time(6,0,0))"), 2021.0);
    assert_eq!(ev("month(date(2021,3,15))"), 3.0);
    assert_eq!(ev("day(date(2021,3,15))"), 15.0);
    assert_eq!(ev("weekday(date(2021,3,14))"), 0.0);
    assert_eq!(ev("weekday(date(2021,3,15))"), 1.0);
    assert_eq!(ev("weekday(date(2020,1,1))"), 3.0);
    // Leap days and the century rules.
    assert_eq!(ev("day(date(2000,2,29))"), 29.0);
    assert_eq!(ev("month(date(1900,3,1)-1)"), 2.0);
    assert_eq!(ev("day(date(1900,3,1)-1)"), 28.0);
    // Impossible dates are missing (Origin gave missing for month 14; for 30 February it gave an
    // unrelated number, which we do not copy).
    assert!(ev("date(2021,14,1)").is_nan());
    assert!(ev("date(2021,2,30)").is_nan());
    // T262: a missing input and a number with no date give -1, as Origin 2016 writes.
    assert_eq!(ev("year(na())"), -1.0);
}

#[test]
fn date_and_time_parts_follow_origins_range_and_give_minus_one_without_a_date() {
    // Measured in Origin 2016 on 2026-11-20 (T262, re-workspace/scratch/t262/range*.out.txt): the
    // value, then year, month, day, weekday, hour, minute, second.
    let rows: [(f64, [f64; 7]); 22] = [
        (-1_000_000.0, [-1.0, -1.0, -1.0, -1.0, -1.0, -1.0, -1.0]),
        (-100.0, [-1.0, -1.0, -1.0, -1.0, 0.0, 0.0, 0.0]),
        (-0.25, [-1.0, -1.0, -1.0, -1.0, 18.0, 0.0, 0.0]),
        (-1.25, [-1.0, -1.0, -1.0, -1.0, 18.0, 0.0, 0.0]),
        (-2.75, [-1.0, -1.0, -1.0, -1.0, 6.0, 0.0, 0.0]),
        (0.999, [-1.0, -1.0, -1.0, -1.0, 23.0, 58.0, 33.6]),
        (1.0, [-1.0; 7]),
        (1_721_426.0, [-1.0; 7]),
        (1_757_582.0, [-1.0; 7]),
        (1_757_583.0, [99.0, 12.0, 31.0, 4.0, 0.0, 0.0, 0.0]),
        (1_757_583.99, [99.0, 12.0, 31.0, 4.0, 0.0, 14.0, 24.0]),
        (1_757_584.25, [100.0, 1.0, 1.0, 5.0, 18.0, 0.0, 0.0]),
        (2_299_159.25, [1582.0, 10.0, 14.0, 4.0, 18.0, 0.0, 0.0]),
        (2_299_160.0, [1582.0, 10.0, 15.0, 5.0, 0.0, 0.0, 0.0]),
        (2_415_016.9, [1899.0, 12.0, 28.0, 4.0, 2.0, 24.0, 0.0]),
        (2_415_017.75, [1899.0, 12.0, 29.0, 5.0, 6.0, 0.0, 0.0]),
        (2_415_018.25, [1899.0, 12.0, 30.0, 6.0, 6.0, 0.0, 0.0]),
        (2_415_019.5, [1899.0, 12.0, 31.0, 0.0, 12.0, 0.0, 0.0]),
        (2_000_000.1, [763.0, 9.0, 19.0, 4.0, 21.0, 36.0, 0.0]),
        (5_373_483.0, [9999.0, 12.0, 31.0, 5.0, 0.0, 0.0, 0.0]),
        (5_373_483.25, [-1.0; 7]),
        (40_000_000.0, [-1.0; 7]),
    ];
    let names = ["year", "month", "day", "weekday", "hour", "minute", "second"];
    for (v, want) in rows {
        for (name, w) in names.iter().zip(want) {
            let got = ev(&format!("{name}({v})"));
            assert!((got - w).abs() < 1e-9, "{name}({v}) = {got}, Origin {w}");
        }
    }
    // An empty cell: -1 from all seven.
    for name in names {
        assert_eq!(ev(&format!("{name}(na())")), -1.0, "{name}");
    }
}

#[test]
fn today_and_now_come_from_the_host() {
    struct Clock;
    impl Host for Clock {
        fn variable(&self, _: &str) -> Option<f64> {
            None
        }
        fn cell(&self, _: &ColumnRef, _: usize) -> Option<f64> {
            None
        }
        fn now(&self) -> f64 {
            2_461_356.928_877_315
        }
    }
    let get = |s: &str| Expr::parse(s).unwrap().eval(&Clock).unwrap();
    assert_eq!(get("now()"), 2_461_356.928_877_315);
    assert_eq!(get("today()"), 2_461_356.0);
    // The system clock default is a plausible date number (after 2020, before 2100).
    let sys = ev("now()");
    assert!((2_458_849.0..2_488_070.0).contains(&sys), "{sys}");
    assert_eq!(ev("today()").fract(), 0.0);
}

#[test]
fn random_numbers_are_seeded_and_distributed() {
    let h = SimpleHost::new();
    let e = Expr::parse("rnd()").unwrap();
    let a = e.eval_rows_seeded(&h, 20_000, 7).unwrap();
    let b = e.eval_rows_seeded(&h, 20_000, 7).unwrap();
    let c = e.eval_rows_seeded(&h, 20_000, 8).unwrap();
    assert_eq!(a, b);
    assert_ne!(a, c);
    assert!(a.iter().all(|v| (0.0..1.0).contains(v)));
    let mean = a.iter().sum::<f64>() / a.len() as f64;
    assert!((mean - 0.5).abs() < 0.01, "{mean}");
    // Every row gets its own draw (Origin does as well).
    assert_ne!(a[0], a[1]);
    // Two calls in one formula are independent streams.
    let two = Expr::parse("rnd() - rnd()").unwrap().eval_rows_seeded(&h, 100, 1).unwrap();
    assert!(two.iter().any(|v| *v != 0.0));
    let g = Expr::parse("grnd()").unwrap().eval_rows_seeded(&h, 20_000, 3).unwrap();
    let m = g.iter().sum::<f64>() / g.len() as f64;
    let var = g.iter().map(|v| (v - m) * (v - m)).sum::<f64>() / (g.len() - 1) as f64;
    assert!(m.abs() < 0.03, "{m}");
    assert!((var - 1.0).abs() < 0.05, "{var}");
}

#[test]
fn lookup_cell_and_distance() {
    // Origin compares the texts of the values: the row of the largest ref text not above x's.
    let b: Vec<f64> = PROBE.iter().map(|v| v * 10.0).collect();
    let host = SimpleHost::new().short("A", &PROBE).short("B", &b).column(ColumnRef::Index(1), &PROBE);
    let run = |s: &str| Expr::parse(s).unwrap().eval(&host).unwrap();
    assert_eq!(run("lookup(9,col(A),col(B))"), 90.0);
    assert_eq!(run("lookup(1,col(A),col(B))"), 10.0);
    // A = 3,1,4,1,5,missing,9,2,6: the largest text not above "2.5" is "2"; missing finds the missing row.
    assert_eq!(run("lookup(2.5,col(A),col(B))"), 20.0);
    assert_eq!(run("lookup(2.5,col(A))"), 2.0);
    // "10" sorts between "1" and "2".
    assert_eq!(run("lookup(10,col(A),col(B))"), 10.0);
    assert!(run("lookup(0,col(A),col(B))").is_nan());
    assert!(run("lookup(na(),col(A),col(B))").is_nan());
    assert!(run("lookup(-5,col(A),col(B))").is_nan());
    // Origin: cell(2,1) = 1, cell(1,1) = 3, cell(1.6,1) = 1 (rounds to row 2), cell(6,1), cell(10,1),
    // cell(0,1) and cell(1,0) all missing.
    assert_eq!(run("cell(2,1)"), 1.0);
    assert_eq!(run("cell(1,1)"), 3.0);
    assert_eq!(run("cell(1.6,1)"), 1.0);
    for s in ["cell(6,1)", "cell(10,1)", "cell(0,1)", "cell(1,0)", "cell(1,2)"] {
        assert!(run(s).is_nan(), "{s}");
    }
    // Origin: distance(x1,y1,x2,y2) is the Euclidean distance; (A,1)-(A+3,5) is 5.
    same(&rows("distance(col(A),1,col(A)+3,5)"), &[5.0, 5.0, 5.0, 5.0, 5.0, NAN, 5.0, 5.0, 5.0]);
    assert_eq!(ev("distance(0,0,3,4)"), 5.0);
}

// ---------------------------------------------------------------------------------------------
// Text values and string functions. Expected values were measured in Origin with
// tools/origin-ref/run-labtalk-lines.ps1 (probes c1 to c7 in re-workspace/scratch/expr-funcs2/,
// local only): a Text & Numeric column filled with the cells below, then `col(X)=<formula>`.
// ---------------------------------------------------------------------------------------------

use crate::Value;

#[derive(Clone)]
enum Cell {
    N(f64),
    S(&'static str),
}

struct TextHost {
    cols: Vec<(&'static str, Vec<Cell>)>,
}

impl TextHost {
    fn find(&self, c: &ColumnRef) -> Option<&Vec<Cell>> {
        match c {
            ColumnRef::Short(n) => self.cols.iter().find(|(k, _)| k.eq_ignore_ascii_case(n)).map(|(_, v)| v),
            _ => None,
        }
    }
}

impl Host for TextHost {
    fn variable(&self, _name: &str) -> Option<f64> {
        None
    }
    fn cell(&self, col: &ColumnRef, row: usize) -> Option<f64> {
        Some(match self.find(col)?.get(row)? {
            Cell::N(x) => *x,
            Cell::S(_) => f64::NAN,
        })
    }
    fn has_column(&self, col: &ColumnRef) -> bool {
        self.find(col).is_some()
    }
    fn column_len(&self, col: &ColumnRef) -> usize {
        self.find(col).map_or(0, Vec::len)
    }
    fn text_cell(&self, col: &ColumnRef, row: usize) -> Option<String> {
        match self.find(col)?.get(row)? {
            Cell::S(s) => Some((*s).to_string()),
            Cell::N(_) => None,
        }
    }
    fn column_has_text(&self, col: &ColumnRef) -> bool {
        self.find(col).is_some_and(|v| v.iter().any(|c| matches!(c, Cell::S(_))))
    }
}

/// Column A of probe c2: Hello, "  World  ", abcabc, 12.5, "", Hello World, 42, missing, "-1e3".
fn probe_a() -> TextHost {
    use Cell::{N, S};
    TextHost {
        cols: vec![(
            "A",
            vec![
                S("Hello"),
                S("  World  "),
                S("abcabc"),
                N(12.5),
                S(""),
                S("Hello World"),
                N(42.0),
                N(f64::NAN),
                S("-1e3"),
            ],
        )],
    }
}

fn texts(host: &TextHost, src: &str) -> Vec<String> {
    let n = host.cols[0].1.len();
    Expr::parse(src)
        .unwrap_or_else(|e| panic!("{src}: {e}"))
        .eval_values(host, n)
        .unwrap_or_else(|e| panic!("{src}: {e}"))
        .into_iter()
        .map(|v| match v {
            Value::Text(s) => s,
            Value::Num(x) if x.is_nan() => "<missing>".to_string(),
            Value::Num(x) => format!("{x}"),
        })
        .collect()
}

#[test]
fn string_functions_match_origin() {
    let h = probe_a();
    let t = |src: &str, want: [&str; 9]| assert_eq!(texts(&h, src), want, "{src}");
    t("col(A)$", ["Hello", "  World  ", "abcabc", "12.5", "", "Hello World", "42", "--", "-1e3"]);
    t("right(col(A)$,3)", ["llo", "d  ", "abc", "2.5", "", "rld", "42", "--", "1e3"]);
    t("mid(col(A)$,2,3)", ["ell", " Wo", "bca", "2.5", "", "ell", "2", "-", "1e3"]);
    t("mid(col(A)$,0,3)", ["Hel", "  W", "abc", "12.", "", "Hel", "42", "--", "-1e"]);
    t("mid(col(A)$,3)", ["llo", "World  ", "cabc", ".5", "", "llo World", "", "", "e3"]);
    t("left(col(A)$,2)", ["He", "  ", "ab", "12", "", "He", "42", "--", "-1"]);
    t("left(col(A)$,-1)", ["", "", "", "", "", "", "", "", ""]);
    t("right(col(A)$,0)", ["", "", "", "", "", "", "", "", ""]);
    t("trim(col(A)$)", ["Hello", "World", "abcabc", "12.5", "", "Hello World", "42", "--", "-1e3"]);
    t("lower(col(A)$)", ["hello", "  world  ", "abcabc", "12.5", "", "hello world", "42", "--", "-1e3"]);
    t("upper(col(A)$)", ["HELLO", "  WORLD  ", "ABCABC", "12.5", "", "HELLO WORLD", "42", "--", "-1E3"]);
    t("replace(col(A)$,2,2,\"ZZ\")", ["HZZlo", " ZZorld  ", "aZZabc", "1ZZ5", "", "HZZlo World", "4ZZ", "-ZZ", "-ZZ3"]);
    t("col(A)$+\"!\"", ["Hello!", "  World  !", "abcabc!", "12.5!", "!", "Hello World!", "42!", "--!", "-1e3!"]);
    t(
        "\"pre-\"+col(A)$",
        [
            "pre-Hello",
            "pre-  World  ",
            "pre-abcabc",
            "pre-12.5",
            "pre-",
            "pre-Hello World",
            "pre-42",
            "pre---",
            "pre--1e3",
        ],
    );
    // Numbers: find and search count from 1 and give -1 for no match; len counts characters.
    t("find(col(A)$,\"c\")", ["-1", "-1", "3", "-1", "-1", "-1", "-1", "-1", "-1"]);
    t("find(col(A)$,\"c\",4)", ["-1", "-1", "6", "-1", "-1", "-1", "-1", "-1", "-1"]);
    t("search(col(A)$,\"WORLD\")", ["-1", "3", "-1", "-1", "-1", "7", "-1", "-1", "-1"]);
    t("len(col(A)$)", ["5", "9", "6", "4", "0", "11", "2", "2", "4"]);
    t("len(col(A))", ["5", "9", "6", "4", "0", "11", "2", "2", "4"]);
    t("col(A)$==\"Hello\"", ["1", "0", "0", "0", "0", "0", "0", "0", "0"]);
    t("col(A)==\"Hello\"", ["1", "0", "0", "0", "0", "0", "0", "0", "0"]);
    t("exact(col(A)$,\"hello\")", ["0"; 9]);
    t("exact(col(A)$,\"Hello\")", ["1", "0", "0", "0", "0", "0", "0", "0", "0"]);
}

#[test]
fn substitute_uses_origins_replacement_then_search_argument_order() {
    // Origin's documented example and signature (replacement before search):
    // https://docs.originlab.com/labtalk/ref/substitute-func/
    for (src, expected) in [
        (r#"Substitute("abcdefabcdef",12,"bcd",0)$"#, "a12efa12ef"),
        (r#"substitute("raw/raw/raw","clean","raw")"#, "clean/clean/clean"),
        (r#"substitute("raw/raw/raw","clean","raw",1)$"#, "clean/raw/raw"),
        (r#"substitute("raw/raw/raw","clean","raw",2)$"#, "raw/clean/raw"),
        (r#"substitute("raw/raw/raw","clean","raw",3)$"#, "raw/raw/clean"),
        (r#"substitute("raw/raw/raw","clean","raw",4)$"#, "raw/raw/raw"),
        (r#"substitute("raw","","raw")$"#, ""),
        (r#"substitute("raw","raw/raw","raw")$"#, "raw/raw"),
        (r#"substitute("RAW/raw","clean","raw")$"#, "RAW/clean"),
        (r#"substitute("é.µ.é","界","é",2)$"#, "é.µ.界"),
        (r#"substitute("a.b.[c]","/",".")$"#, "a/b/[c]"),
        (r#"substitute("aaaaa","X","aa")$"#, "XXa"),
    ] {
        let values = Expr::parse(src).unwrap().eval_values(&SimpleHost::new(), 1).unwrap();
        assert_eq!(values, [Value::Text(expected.into())], "{src}");
    }
}

#[test]
fn substitute_handles_empty_search_and_invalid_occurrences_without_changing_text() {
    // Cases that change nothing: a negative occurrence (measured), an empty search (Argos).
    for src in [
        r#"substitute("raw","clean","")$"#,
        r#"substitute("raw","clean","raw",-1)$"#,
        // 1.5 rounds to the second occurrence, which "raw" does not have.
        r#"substitute("raw","clean","raw",1.5)$"#,
        // An infinite cell (column I; formulas themselves no longer make infinity, T685).
        r#"substitute("raw","clean","raw",col(I))$"#,
        r#"substitute("raw","clean","raw",1e100)$"#,
    ] {
        let host = SimpleHost::new().short("I", &[f64::INFINITY]);
        assert_eq!(Expr::parse(src).unwrap().eval_values(&host, 1).unwrap(), [Value::Text("raw".into())], "{src}");
    }
}

#[test]
fn substitute_reads_text_arguments_and_numeric_occurrences_from_columns() {
    let host = TextHost {
        cols: vec![
            ("A", vec![Cell::S("raw/raw"), Cell::S("raw/raw"), Cell::S("")]),
            ("B", vec![Cell::S("clean"), Cell::S("é"), Cell::S("x")]),
            ("C", vec![Cell::S("raw"), Cell::S("raw"), Cell::S("raw")]),
            ("D", vec![Cell::N(1.0), Cell::N(2.0), Cell::N(0.0)]),
        ],
    };
    let expr = Expr::parse("substitute(col(A),col(B),col(C),col(D))$").unwrap();
    assert_eq!(expr.columns(), ["A", "B", "C", "D"].map(|n| ColumnRef::Short(n.into())));
    assert_eq!(texts(&host, "substitute(col(A),col(B),col(C),col(D))$"), ["clean/raw", "raw/é", ""]);
    assert!(expr.eval_rows(&host, 3).unwrap().iter().all(|x| x.is_nan()));
    assert!(expr.compile(&host).is_err(), "compiled numeric expressions still reject text");
}

#[test]
fn dollar_suffix_is_accepted_on_text_functions_only() {
    let src = r#"upper(substitute("raw","clean","raw")$)$+left("-tail",1)$"#;
    assert_eq!(Expr::parse(src).unwrap().eval_values(&SimpleHost::new(), 1).unwrap(), [Value::Text("CLEAN-".into())]);
    for src in ["2$", "sin(1)$", r#"len("raw")$"#, r#"substitute("a","b")$"#, r#"substitute("a","b","c",1,2)$"#] {
        assert!(Expr::parse(src).is_err(), "{src}");
    }
}

struct LabelHost;

#[test]
fn char_and_code_follow_documented_codes_and_empty_text_rule() {
    for (src, expected) in [
        ("char(65)$", "A"),
        ("char(97)", "a"),
        ("char(181)$", "µ"),
        ("char(956)$", "μ"),
        ("char(30028)$", "界"),
        ("char(10)$", "\n"),
    ] {
        assert_eq!(
            Expr::parse(src).unwrap().eval_values(&SimpleHost::new(), 1).unwrap(),
            [Value::Text(expected.into())],
            "{src}"
        );
    }
    for (src, expected) in [
        (r#"code("abc")"#, 97.0),
        (r#"code("ABC")"#, 65.0),
        (r#"code("")"#, 0.0),
        (r#"code("µA")"#, 181.0),
        (r#"code("界面")"#, 30028.0),
        ("code(char(65535)$)", 65535.0),
    ] {
        assert_eq!(Expr::parse(src).unwrap().eval_rows(&SimpleHost::new(), 1).unwrap(), [expected], "{src}");
    }
}

#[test]
fn char_rejects_invalid_codes_without_invalid_unicode_or_panics() {
    let host = SimpleHost::new().short("I", &[f64::INFINITY]);
    // Origin drops the fraction.
    assert_eq!(Expr::parse("char(66.5)$").unwrap().eval_values(&host, 1).unwrap(), [Value::Text("B".into())]);
    for n in ["0", "-1", "65536", "55296", "57343", "na()", "col(I)"] {
        let src = format!("char({n})$");
        assert_eq!(Expr::parse(&src).unwrap().eval_values(&host, 1).unwrap(), [Value::Text(String::new())], "{src}");
    }
    for src in ["char()", "code()", "char(1,2)", r#"code("a")$"#] {
        assert!(Expr::parse(src).is_err(), "{src}");
    }
}

#[test]
fn char_reads_numeric_columns_and_code_reads_text_columns() {
    let h = SimpleHost::new().short("A", &[65.0, 181.0, 0.0, f64::NAN]);
    assert_eq!(
        Expr::parse("char(col(A))$").unwrap().eval_values(&h, 4).unwrap(),
        ["A", "µ", "", ""].map(|s| Value::Text(s.into()))
    );
    let h = TextHost { cols: vec![("A", vec![Cell::S("alpha"), Cell::S("µA"), Cell::S("")])] };
    assert_eq!(texts(&h, "code(col(A))"), ["97", "181", "0"]);
    assert_eq!(texts(&h, "char(code(col(A)))$"), ["a", "µ", ""]);
}

#[test]
fn format_accepts_texts_explicit_formats_and_its_documented_example() {
    for (src, expected) in [
        (r#"Format(123000,"E*3")$"#, "123k"),
        (r#"format(2.01232,"*3")$"#, "2.01"),
        (r#"format(12.5,".0")$"#, "13"),
        (r#"format(1.25,".2")$"#, "1.25"),
        (r#"format(na(),".2")$"#, "--"),
        ("format(1234.5678)$", "1234.5678"),
    ] {
        assert_eq!(
            Expr::parse(src).unwrap().eval_values(&SimpleHost::new(), 1).unwrap(),
            [Value::Text(expected.into())],
            "{src}"
        );
    }
    for src in ["format()", r#"format(1,"*3",2)"#] {
        let err = Expr::parse(src).unwrap_err();
        assert!(err.to_string().contains("function 'format'"), "{err}");
    }
}

#[test]
fn text_and_format_read_numeric_values_and_text_format_columns() {
    let h = TextHost {
        cols: vec![
            ("A", vec![Cell::N(12.5), Cell::N(123000.0), Cell::S("sample"), Cell::N(f64::NAN)]),
            ("B", vec![Cell::S(".2"), Cell::S("E*3"), Cell::S("*3"), Cell::S(".1")]),
        ],
    };
    for name in ["text", "format"] {
        assert_eq!(texts(&h, &format!("{name}(col(A),col(B))$")), ["12.50", "123k", "--", "--"]);
    }
    let e = Expr::parse("format(col(A),col(B))$").unwrap();
    assert_eq!(e.data_columns(), [ColumnRef::Short("A".into()), ColumnRef::Short("B".into())]);
}

#[test]
fn text_uses_the_hosts_display_hook_only_for_a_direct_cell_without_an_explicit_format() {
    struct DisplayHost;
    impl Host for DisplayHost {
        fn variable(&self, _name: &str) -> Option<f64> {
            None
        }
        fn cell(&self, _col: &ColumnRef, row: usize) -> Option<f64> {
            [12.345, 6.789].get(row).copied()
        }
        fn formatted_numeric_cell(&self, _col: &ColumnRef, row: usize) -> Option<String> {
            ["12.35", "6.79"].get(row).map(|s| (*s).into())
        }
    }
    for (src, expected) in [
        ("text(col(A))$", ["12.35", "6.79"]),
        ("text(col(A)[2])$", ["6.79", "6.79"]),
        ("text(col(A)+0)$", ["12.345", "6.789"]),
        ("format(col(A))$", ["12.345", "6.789"]),
        (r#"text(col(A),"*")$"#, ["12.345", "6.789"]),
        (r#"text(col(A),"")$"#, ["12.345", "6.789"]),
    ] {
        assert_eq!(
            Expr::parse(src).unwrap().eval_values(&DisplayHost, 2).unwrap(),
            expected.map(|s| Value::Text(s.into())),
            "{src}"
        );
    }
}

impl Host for LabelHost {
    fn variable(&self, name: &str) -> Option<f64> {
        (name == "L").then_some(2.0)
    }
    fn cell(&self, _col: &ColumnRef, row: usize) -> Option<f64> {
        (row < 3).then_some((row + 1) as f64)
    }
    fn has_column(&self, col: &ColumnRef) -> bool {
        matches!(col, ColumnRef::Short(n) if n == "A")
            || matches!(col, ColumnRef::Index(1))
            || matches!(col, ColumnRef::Long(n) if n == "Current µA")
    }
    fn column_label(&self, _col: &ColumnRef, label: crate::ColumnLabel) -> Option<String> {
        use crate::ColumnLabel::*;
        Some(
            match label {
                ShortName => "A",
                LongName => "Current µA",
                Units => "2.5",
                Comments => "calibrated",
                Formula => "i*2",
            }
            .into(),
        )
    }
}

#[test]
fn column_label_rows_are_scalar_text_or_numeric_values() {
    for (src, expected) in [
        ("col(A)[G]$", "A"),
        ("col(A)[L]$", "Current µA"),
        ("col(A)[U]$", "2.5"),
        ("col(A)[C]$", "calibrated"),
        ("col(A)[O]$", "i*2"),
        ("wcol(1)[L]$", "Current µA"),
        (r#"col("Current µA")[L]$"#, "Current µA"),
        ("upper(col(A)[L]$)$", "CURRENT µA"),
    ] {
        let e = Expr::parse(src).unwrap();
        assert_eq!(e.eval_values(&LabelHost, 3).unwrap(), vec![Value::Text(expected.into()); 3], "{src}");
        assert!(e.compile(&LabelHost).is_err(), "{src}");
    }
    let numeric = Expr::parse("col(A)[U]*col(A)").unwrap();
    assert_eq!(numeric.eval_rows(&LabelHost, 3).unwrap(), [2.5, 5.0, 7.5]);
    assert_eq!(numeric.compile(&LabelHost).unwrap().eval_row(1), 5.0);
    assert!(Expr::parse("col(A)[L]").unwrap().eval(&LabelHost).unwrap().is_nan());
}

#[test]
fn column_labels_have_separate_dependencies_and_take_precedence_over_variables() {
    let e = Expr::parse(r#"col(A)[L]$+text(col(2))+col(A)[U]$"#).unwrap();
    assert!(e.variables().is_empty());
    assert_eq!(e.columns(), [ColumnRef::Short("A".into()), ColumnRef::Index(2)]);
    assert_eq!(e.data_columns(), [ColumnRef::Index(2)]);
    assert_eq!(e.label_columns(), [ColumnRef::Short("A".into())]);
    // A standalone L names the header even when a variable L exists. An expression still
    // indexes data rows, and i remains the ordinary per-row index.
    assert_eq!(Expr::parse("col(A)[L+0]$").unwrap().eval_values(&LabelHost, 1).unwrap(), [Value::Text("2".into())]);
    assert_eq!(
        Expr::parse("col(A)[i]$").unwrap().eval_values(&LabelHost, 3).unwrap(),
        ["1", "2", "3"].map(|s| Value::Text(s.into()))
    );
    let plain = SimpleHost::new().short("A", &[1.0]);
    assert_eq!(Expr::parse("col(A)[L]$").unwrap().eval_values(&plain, 1).unwrap(), [Value::Text(String::new())]);
    for src in ["col(Q)[L]$", "col(Q)[U]"] {
        let error = Expr::parse(src).unwrap().eval_values(&LabelHost, 1).unwrap_err();
        assert!(error.to_string().contains("unknown column col(Q)"), "{error}");
    }
}

#[test]
fn a_bare_column_is_text_only_where_text_is_wanted() {
    let h = probe_a();
    // Origin: col(O)=col(A) copies the text cells; arithmetic sees text as missing.
    let copy = texts(&h, "col(A)");
    assert_eq!(copy[0], "Hello");
    assert_eq!(copy[3], "12.5");
    assert_eq!(copy[4], "", "an empty text stays an empty text (a column stores it as a missing cell)");
    assert_eq!(copy[7], "<missing>");
    let plus = texts(&h, "col(A)+1");
    assert_eq!(
        plus,
        ["<missing>", "<missing>", "<missing>", "13.5", "<missing>", "<missing>", "43", "<missing>", "<missing>"]
    );
    // The numbers of the formula, for a caller that wants numbers only.
    let rows = Expr::parse("col(A)").unwrap().eval_rows(&h, 9).unwrap();
    assert!(rows[0].is_nan());
    assert_eq!(rows[3], 12.5);
    // value() reads a number out of text.
    let v = texts(&h, "value(col(A)$)+1");
    assert_eq!(v[3], "13.5");
    assert_eq!(v[6], "43");
    assert_eq!(v[0], "<missing>");
}

#[test]
fn compare_and_the_text_of_two_columns() {
    use Cell::{N, S};
    // Probe c3: A = Hello b abcabc 12.5 "" . 42 "3"; B = Help a ABCABC 1 x q 2 3.
    let h = TextHost {
        cols: vec![
            ("A", vec![S("Hello"), S("b"), S("abcabc"), N(12.5), S(""), N(f64::NAN), N(42.0), S("3")]),
            ("B", vec![S("Help"), S("a"), S("ABCABC"), N(1.0), S("x"), S("q"), N(2.0), N(3.0)]),
        ],
    };
    let r = |src: &str| texts(&h, src);
    // compare is 1 for equal texts, case matters unless the third argument is 0.
    assert_eq!(r("compare(col(A)$,col(B)$)"), ["0", "0", "0", "0", "0", "0", "0", "1"]);
    assert_eq!(r("compare(col(A)$,col(B)$,0)")[2], "1");
    assert_eq!(r("compare(col(A)$,col(B)$,1)")[2], "0");
    // + joins two texts; between two bare columns it is the number sum, with text as missing.
    assert_eq!(r("col(A)$+col(B)$")[..3], ["HelloHelp", "ba", "abcabcABCABC"]);
    let sum = r("col(A)+col(B)");
    assert_eq!(sum[3], "13.5");
    assert_eq!(sum[6], "44");
    assert!([0, 1, 2, 4, 5, 7].iter().all(|&k| sum[k] == "<missing>"));
    // A number added to a text adds nothing (Origin: "n=" + len(...) is "n=").
    assert_eq!(r("col(A)$ + \"n=\" + len(col(A)$)")[..2], ["Hellon=", "bn="]);
    // Ordered comparison of texts is missing.
    assert_eq!(r("col(A)$ < col(B)$")[0], "<missing>");
}

#[test]
fn text_of_numbers_matches_origin_formats() {
    use crate::text::format_number as f;
    // *n significant digits (Origin: text(col(A),"*3") and "*5").
    assert_eq!(f(3.14259, "*3"), "3.14");
    assert_eq!(f(1234.5678, "*3"), "1.23E+03");
    assert_eq!(f(0.000123456, "*3"), "1.23E-04");
    assert_eq!(f(-42.0, "*3"), "-42.0");
    assert_eq!(f(1e10, "*3"), "1.00E+10");
    assert_eq!(f(0.0, "*3"), "0.00");
    assert_eq!(f(f64::NAN, "*3"), "--");
    assert_eq!(f(1234.5678, "*5"), "1234.6");
    assert_eq!(f(-0.5, "*3"), "-0.500");
    assert_eq!(f(100.0, "*3"), "100");
    assert_eq!(f(999.5, "*3"), "1000");
    assert_eq!(f(12345.0, "*1"), "1E+04");
    assert_eq!(f(2.5, "*1"), "3");
    // .n decimals.
    assert_eq!(f(3.14259, ".2"), "3.14");
    assert_eq!(f(1234.5678, ".2"), "1234.57");
    assert_eq!(f(0.000123456, ".2"), "1.23E-04");
    assert_eq!(f(-42.0, ".2"), "-42.00");
    assert_eq!(f(1e6, ".2"), "1000000.00");
    assert_eq!(f(1234567.0, ".2"), "1.23E+06");
    assert_eq!(f(0.001234, ".2"), "0.00");
    // E*n: engineering notation with a unit prefix.
    assert_eq!(f(1234.5678, "E*3"), "1.23k");
    assert_eq!(f(12345.0, "E*3"), "12.3k");
    assert_eq!(f(0.001234, "E*3"), "1.23m");
    assert_eq!(f(-0.5, "E*3"), "-500m");
    assert_eq!(f(1e10, "E*3"), "10.0G");
    assert_eq!(f(100.0, "E*3"), "100");
    assert_eq!(f(0.0, "E*3"), "0.00");
    // No format: the general form.
    assert_eq!(f(0.000123456, "*"), "1.23456E-4");
    let h = probe_a();
    assert_eq!(texts(&h, "text(col(A))")[3], "12.5");
    assert_eq!(texts(&h, "text(col(A),\"*3\")+\" V\"")[3], "12.5 V");
    assert_eq!(texts(&h, "text(col(A),\"*3\")")[7], "--");
}

#[test]
fn text_formulas_in_a_numeric_context() {
    let h = probe_a();
    // eval_rows gives numbers and a missing value where the result is text.
    let e = Expr::parse("left(col(A)$,2)").unwrap();
    assert!(e.eval_rows(&h, 9).unwrap().iter().all(|v| v.is_nan()));
    // A string function with a number as the result is a number in every row.
    let n = Expr::parse("len(col(A)$)*2").unwrap().eval_rows(&h, 9).unwrap();
    assert_eq!(n[0], 10.0);
    // On a host without text, `col(A)$` is the text of the number.
    let a = [1.5, f64::NAN];
    let plain = SimpleHost::new().short("A", &a);
    let v = Expr::parse("col(A)$+\"x\"").unwrap().eval_values(&plain, 2).unwrap();
    assert_eq!(v, [Value::Text("1.5x".into()), Value::Text("--x".into())]);
    // The subscript form and errors.
    let v = Expr::parse("col(A)[2]$").unwrap().eval_values(&plain, 1).unwrap();
    assert_eq!(v, [Value::Text("--".into())]);
    assert!(Expr::parse("left(col(A)$)").is_err());
    assert!(Expr::parse("2$").is_err());
    // compile() has no text values.
    assert!(Expr::parse("col(A)$").unwrap().compile(&plain).is_err());
}

#[test]
fn j_is_a_variable_the_host_provides() {
    let host = SimpleHost::new().var("j", 3.0);
    assert_eq!(Expr::parse("j*10 + 1").unwrap().eval(&host).unwrap(), 31.0);
    assert_eq!(Expr::parse("j*10").unwrap().variables(), ["j"]);
    let e = err("j + 1");
    assert!(e.to_string().contains("unknown variable 'j'"), "{e}");
}

#[test]
fn a_column_given_relative_to_j_parses_and_prints() {
    let e = Expr::parse("wcol(j-1)*2 + col(j+3) - COL(j) + wcol(J)").unwrap();
    assert_eq!(
        e.columns(),
        [ColumnRef::Relative(-1), ColumnRef::Relative(3), ColumnRef::Short("j".into()), ColumnRef::Short("J".into()),]
    );
    assert_eq!(ColumnRef::Relative(-1).to_string(), "col(j-1)");
    assert_eq!(ColumnRef::Relative(2).to_string(), "col(j+2)");
    assert_eq!(ColumnRef::Relative(0).to_string(), "col(j)");
    assert_eq!(Expr::parse("col(j-0)").unwrap().columns(), [ColumnRef::Relative(0)]);
}

#[test]
fn a_relative_column_needs_a_whole_offset() {
    for src in ["col(j-)", "col(j+x)", "col(j-1.5)", "col(j*2)", "col(j-1"] {
        assert!(Expr::parse(src).is_err(), "{src}");
    }
    // Other names are not relative: `col(k-1)` is still a syntax error as before.
    assert!(Expr::parse("col(k-1)").is_err());
}

#[test]
fn a_relative_column_is_found_by_a_host_that_registers_it() {
    let data = [1.0, 2.0, 3.0];
    let host = SimpleHost::new().var("j", 2.0).column(ColumnRef::Relative(-1), &data);
    let e = Expr::parse("col(j-1)*j").unwrap();
    assert_eq!(e.eval_rows(&host, 3).unwrap(), [2.0, 4.0, 6.0]);
    let e = Expr::parse("col(j+5)").unwrap().eval_rows(&host, 3).unwrap_err();
    assert!(e.to_string().contains("unknown column col(j+5)"), "{e}");
}

#[test]
fn hour_minute_and_second_of_a_date_time_number() {
    // T239, Argos's rule (not measured): the time of day rounded to the millisecond.
    assert_eq!(ev("hour(date(2020,1,1)+0.75)"), 18.0);
    assert_eq!(ev("minute(date(2020,1,1)+0.75)"), 0.0);
    assert_eq!(ev("hour(date(2020,1,1)+time(12,0,30))"), 12.0);
    assert_eq!(ev("second(date(2020,1,1)+time(12,0,30))"), 30.0);
    let t = "date(2020,1,1)+time(12,34,56.789)";
    assert_eq!((ev(&format!("hour({t})")), ev(&format!("minute({t})"))), (12.0, 34.0));
    assert_eq!(ev(&format!("second({t})")), 56.789);
    // A pure time and a negative number: the fraction of the day.
    assert_eq!(ev("hour(time(13,30,15))"), 13.0);
    assert_eq!(ev("minute(time(13,30,15))"), 30.0);
    assert_eq!(ev("hour(-0.25)"), 18.0);
    // A hair below midnight rounds to the next day's 0:00:00.
    assert_eq!(ev("hour(date(2020,1,1)+0.999999999999)"), 0.0);
    assert_eq!(ev("second(date(2020,1,1)+0.9999999)"), 59.991);
    assert_eq!((ev("hour(na())"), ev("second(na())")), (-1.0, -1.0), "T262: -1 as Origin");
}

/// Text result of a formula.
fn ev_text(src: &str) -> String {
    let v = Expr::parse(src).unwrap_or_else(|e| panic!("{src}: {e}")).eval_values(&SimpleHost::new(), 1).unwrap();
    v.into_iter().next().map(crate::Value::into_text).unwrap_or_default()
}

#[test]
fn numextract_and_numbreak_follow_origins_reference() {
    // T265: OriginLab's NumExtract and NumBreak pages (Origin 2026 SR1), their examples.
    assert_eq!(ev_text(r#"numextract("1-413-586-2013",2)"#), "413");
    assert_eq!(ev_text(r#"numextract("1-413-586-2013",0)"#), "2013", "0 is the last run");
    assert_eq!(ev_text(r#"NumExtract("Jan-12")"#), "12", "a - is not a minus sign");
    assert_eq!(ev_text(r#"NumExtract("abcd12,343")"#), "12");
    assert_eq!(ev_text(r#"NumExtract("abcd12,343", 1, 1)"#), "12,343", "decimal 1: the comma joins");
    assert_eq!(ev_text(r#"numextract("v1.25x")"#), "1.25", "the period between digits joins");
    assert_eq!(ev_text(r#"numextract("abc", 1)"#), "", "no run: empty text");
    assert_eq!(ev_text(r#"numextract("a1b2", 3)"#), "");
    assert_eq!(ev(r#"value(numextract("T=37.5 C"))"#), 37.5);
    assert_eq!(ev(r#"Numbreak("Jan-12")"#), 5.0);
    assert_eq!(ev(r#"Numbreak("Club45North")"#), 5.0);
    assert_eq!(ev(r#"Numbreak("Club45North", 5)"#), 7.0);
    assert_eq!(ev(r#"Numbreak("Club45North", 3)"#), 5.0);
    assert_eq!(ev(r#"Numbreak("Club45North", 7)"#), 0.0, "no change to the end");
    assert_eq!(ev(r#"NumBreak("abcd12,3", 5)"#), 7.0);
    // The page says -1 here but 0 in its Return section; Argos gives 0, as for every other run.
    assert_eq!(ev(r#"NumBreak("abcd12,343", 5, 1)"#), 0.0);
    assert_eq!(ev(r#"numbreak("abc", 9)"#), 0.0, "an offset past the end");
}

#[test]
fn hour_minute_and_second_match_origins_worksheet_column() {
    // Origin 2016, 2026-11-22 (T239 probe, a worksheet column): hour, minute, second.
    let hms = |x: &str| [format!("hour({x})"), format!("minute({x})"), format!("second({x})")].map(|e| ev(&e));
    assert_eq!(hms("date(2020,1,1)+0.75"), [18.0, 0.0, 0.0]);
    assert_eq!(hms("date(2020,1,1)+0.5+30/86400"), [12.0, 0.0, 30.0]);
    assert_eq!(hms("date(2020,1,1)+(12*3600+34*60+56.789)/86400"), [12.0, 34.0, 56.789]);
    assert_eq!(hms("date(2020,1,1)+0.9999999"), [23.0, 59.0, 59.991]);
    assert_eq!(hms("date(2020,1,1)+59.6/86400"), [0.0, 0.0, 59.6]);
    assert_eq!(hms("time(13,30,15)"), [13.0, 30.0, 15.0]);
    assert_eq!(hms("-0.25"), [18.0, 0.0, 0.0]);
    assert_eq!(hms("1.5"), [-1.0, -1.0, -1.0]);
    assert_eq!(hms("na()"), [-1.0, -1.0, -1.0]);
}

#[test]
fn a_named_range_stands_for_rows_of_a_column() {
    // T400: `Name` is `col(A)[2:4]` inside statistics and vector functions.
    let a = [1.0, 2.0, 3.0, 4.0, 5.0];
    let host = SimpleHost::new().short("A", &a).range("Mid", ColumnRef::Short("A".into()), 2, 4);
    let one = |src: &str| Expr::parse(src).unwrap_or_else(|e| panic!("{src}: {e}")).eval(&host);
    assert_eq!(one("total(Mid)").unwrap(), 9.0);
    assert_eq!(one("mean(mid)").unwrap(), 3.0, "letter case is ignored");
    assert_eq!(one("count(Mid)").unwrap(), 3.0);
    assert_eq!(one("max(Mid) - min(Mid)").unwrap(), 2.0);
    assert_eq!(one("total(Mid) == total(col(A)[2:4])").unwrap(), 1.0);
    let cum = Expr::parse("cumsum(Mid)").unwrap().eval_rows(&host, 3).unwrap();
    assert_eq!(cum, [2.0, 5.0, 9.0]);
    // A range is not a single value; an unknown name in a statistics function says what it needs.
    let bare = one("Mid + 1").unwrap_err().to_string();
    assert!(bare.contains("names a range of cells"), "{bare}");
    let unknown = one("mean(Nope)").unwrap_err().to_string();
    assert!(unknown.contains("is not a named range"), "{unknown}");
    // A named range past the column's end reads the rows that exist.
    let host = SimpleHost::new().short("A", &a).range("Tail", ColumnRef::Short("A".into()), 4, 9);
    assert_eq!(Expr::parse("total(Tail)").unwrap().eval(&host).unwrap(), 9.0);
    // A plain scalar min(x) keeps its meaning.
    assert_eq!(Expr::parse("min(x)").unwrap().eval(&SimpleHost::new().var("x", 7.0)).unwrap(), 7.0);
}

#[test]
fn a_named_block_takes_every_cell_of_its_columns_in_statistics() {
    // T432: Blk is rows 2..3 of A and B.
    let (a, b) = ([1.0, 2.0, 3.0, 4.0], [10.0, 20.0, 30.0]);
    let cols = vec![ColumnRef::Short("A".into()), ColumnRef::Short("B".into())];
    let host = SimpleHost::new().short("A", &a).short("B", &b).block("Blk", cols, 2, 3);
    let one = |src: &str| Expr::parse(src).unwrap_or_else(|e| panic!("{src}: {e}")).eval(&host);
    assert_eq!(one("total(Blk)").unwrap(), 55.0);
    assert_eq!(one("count(blk)").unwrap(), 4.0);
    assert_eq!(one("mean(Blk)").unwrap(), 13.75);
    assert_eq!(one("max(Blk) - min(Blk)").unwrap(), 28.0);
    let bare = one("Blk * 2").unwrap_err().to_string();
    assert!(bare.contains("names a range of cells"), "{bare}");
    let vector = one("cumsum(Blk)").unwrap_err().to_string();
    assert!(vector.contains("block of several columns"), "{vector}");
}

#[test]
fn token_takes_the_nth_word_from_either_end() {
    // T430 (Argos's own): words are runs of letters and digits.
    assert_eq!(ev_text(r#"token("Smith, John A.", 2)"#), "John");
    assert_eq!(ev_text(r#"token("Smith, John A.", -1)"#), "A");
    assert_eq!(ev_text(r#"token("2024-03-17", 2)"#), "03");
    assert_eq!(ev_text(r#"token("a b", 3)"#), "", "no third word");
    assert_eq!(ev_text(r#"token("a b", 0)"#), "");
    assert_eq!(
        ev_text(r#"upper(left(token("ada lovelace", 1), 1)) + ". " + token("ada lovelace", -1)"#),
        "A. lovelace"
    );
}

/// An infinity equals only itself: the relative tolerance of `==` would take `inf <= inf` for equal.
#[test]
fn infinite_cells_equal_only_the_same_infinity() {
    let inf = f64::INFINITY;
    let (a, b) = ([inf, -inf, 1.0], [5.0, inf, inf]);
    let host = SimpleHost::new().short("A", &a).short("B", &b);
    let run = |s: &str| Expr::parse(s).unwrap().eval_rows(&host, 3).unwrap();
    assert_eq!(run("col(A)==col(B)"), [0.0, 0.0, 0.0]);
    assert_eq!(run("col(A)==5"), [0.0, 0.0, 0.0]);
    assert_eq!(run("col(A)!=col(B)"), [1.0, 1.0, 1.0]);
    assert_eq!(run("col(A)==col(A)"), [1.0, 1.0, 1.0]);
}
