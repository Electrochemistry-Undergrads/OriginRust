//! The distribution and special functions of T786: the numbers that OriginLab's function reference prints
//! (docs.originlab.com/labtalk/ref, one page per function), tail codes, ranges of the arguments, and inverses.
//! `dist_reference.rs` compares the values with independent ones.

use argos_expr::{Expr, SimpleHost};

fn ev(src: &str) -> f64 {
    let e = Expr::parse(src).unwrap_or_else(|e| panic!("{src}: {e}"));
    e.eval(&SimpleHost::new()).unwrap_or_else(|e| panic!("{src}: {e}"))
}

fn near(src: &str, want: f64, relative: f64) {
    let got = ev(src);
    assert!((got - want).abs() <= relative * want.abs(), "{src} = {got:e}, not {want:e}");
}

/// `want` as printed on a page, so to half a unit of its last digit; of 14 printed digits the last one can be off.
fn printed(src: &str, want: &str) {
    let got = ev(src);
    let decimals = want.split(['E', 'e']).next().unwrap().split_once('.').map_or(0, |(_, d)| d.len() as i32);
    let exp: i32 = want.split_once(['E', 'e']).map_or(0, |(_, e)| e.parse().unwrap());
    let unit = 10f64.powi(exp - decimals);
    let value: f64 = want.parse().unwrap();
    assert!((got - value).abs() <= 0.51 * unit + 1e-13 * value.abs(), "{src} = {got:e}, printed {want}");
}

fn missing(list: &[&str]) {
    for src in list {
        assert!(ev(src).is_nan(), "{src} = {}", ev(src));
    }
}

#[test]
fn cumulative_probabilities_give_the_printed_numbers() {
    // Upper tails far out: 1 minus the lower tail would be 0.
    printed("gamcdf(150, 2, 2, 1)", "2.0357640909741E-31");
    printed("betacdf(0.9, 2, 25, 1)", "2.35E-24");
    printed("fcdf(1000, 20, 20, 1)", "9.0714457299284E-26");
    printed("chi2cdf(150, 3, 1)", "2.6349139284881E-32");
    printed("logncdf(150, 2, 0.2, 3)", "3.2904785027465E-51");
    printed("betacdf(1, 2, 2)", "1");
    // The page prints 0.49652926200883; mpmath gives 0.4965292626491268 for the formula of the page.
    near("landaucdf(3, 1, 2)", 0.49652926200883, 2e-9);
    near("landaucdf(3, 1, 2)", 0.496_529_262_649_126_8, 1e-13);
    // The page prints 3.110454711125E-27, 4e-4 of its size below what mpmath gives.
    near("tcdf(38.9036068506926, 30, 3)", 3.110454711125E-27, 5e-4);
    near("tcdf(38.9036068506926, 30, 3)", 3.111_812_075_814_259e-27, 1e-13);
    // The page prints 4.1627504389865E-23; mpmath gives 4.162750438986427e-23.
    near("normcdf(9.9, 3)", 4.1627504389865E-23, 1e-13);
    near("normcdf(9.9, 3)", 4.162_750_438_986_427e-23, 1e-14);
    printed("invt(1.753, 15)", "0.95");
    printed("invt(2.764, 10)", "0.99");
    printed("invf(3.682, 2, 15)", "0.94999");
    printed("prob(1.8)", "0.92814");
}

#[test]
fn inverses_and_densities_give_the_printed_numbers() {
    printed("betainv(0.8975362, 8, 10)", "0.5928749129231");
    printed("invprob(0.92814)", "1.8");
    printed("ttable(0.95, 15)", "1.753");
    printed("ttable(0.99, 10)", "2.764");
    printed("ftable(0.95, 2, 15)", "3.68232");
    printed("ftable(0.95, 4, 10)", "3.47805");
    // Argos is more accurate than two printed numbers. The page of landauinv prints 0.69287867482898, where the
    // probability by mpmath is 0.20000002.
    near("landauinv(0.2, 1, 2)", 0.69287867482898, 3e-7);
    near("landauinv(0.2, 1, 2)", 0.692_878_530_858_774_8, 1e-13);
    // The page prints 0.1031123258564; mpmath gives 0.10311232582695594 for the formula of the page.
    near("landaupdf(3, 1, 2)", 0.1031123258564, 1e-9);
    near("landaupdf(3, 1, 2)", 0.103_112_325_826_955_94, 1e-13);
}

#[test]
fn special_functions_give_the_printed_numbers() {
    // The page prints 0.47693627620659; mpmath gives 0.4769362762044699.
    near("inverf(0.5)", 0.47693627620659, 1e-11);
    near("inverf(0.5)", 0.476_936_276_204_469_9, 1e-15);
    printed("incbeta(1, 2, 2)", "1");
    // The upper tail, unlike incbeta and incgamma.
    near("incf(0.5, 1, 2)", 0.55278640450326, 1e-11);
    near("incf(0.5, 1, 2)", 1.0 - 0.2f64.sqrt(), 1e-15);
    printed("incgamma(1, 5)", "0.99326205300093");
    printed("jn(5, 0)", "-0.17759677131434");
    printed("jn(5, 5)", "0.26114054612017");
    printed("y0(5)", "-0.30851762524903");
    printed("yn(5, 3)", "0.14626716269319");
    printed("lambertW(0.25)", "0.203888");
    printed("lambertW(0.5, 0, 0)", "0.351734");
    printed("lambertW(0.75, 0, 1)", "0.286834");
    printed("lambertW(-0.25, -1, 0)", "-2.153292");
}

#[test]
fn tail_codes_choose_the_side() {
    // 1 is the upper tail, 2 or nothing the lower one.
    for call in [
        "normcdf(0.7",
        "tcdf(0.7, 5",
        "chi2cdf(0.7, 5",
        "gamcdf(0.7, 1.5, 2",
        "betacdf(0.7, 3, 2",
        "fcdf(0.7, 3, 2",
        "logncdf(0.7, 0.1, 2",
        "landaucdf(0.7, 0.1, 2",
        "expcdf(0.7, 0.8",
        "raylcdf(0.7, 0.8",
        "logisticcdf(0.7, 0.1, 2",
        "sevcdf(0.7, 0.1, 2",
        "levcdf(0.7, 0.1, 2",
    ] {
        let (upper, lower) = (ev(&format!("{call}, 1)")), ev(&format!("{call}, 2)")));
        assert_eq!(lower, ev(&format!("{call})")), "{call}");
        assert!((upper + lower - 1.0).abs() < 1e-15 && upper > 0.0 && lower > 0.0, "{call}: {upper} {lower}");
        assert!(ev(&format!("{call}, 5)")).is_nan(), "{call}");
    }
    // 3 is both tails together and 4 the middle, for the symmetric distributions only.
    for (call, central) in [("normcdf(-1.3", 0.806_399_030_828_779_3), ("tcdf(-1.3, 7", 0.765_232_164_607_622_8)] {
        near(&format!("{call}, 4)"), central, 1e-10);
        near(&format!("{call}, 3)"), 1.0 - central, 1e-9);
        assert_eq!(ev(&format!("{call}, 3)")), 2.0 * ev(&format!("{call})")));
    }
    near("logncdf(exp(1), 0, 1, 4)", 0.682_689_492_137_085_9, 1e-15);
    missing(&["chi2cdf(1, 2, 3)", "gamcdf(1, 2, 1, 4)", "normcdf(1, 0)", "expcdf(1, 2, 3)"]);
    // 0 is twice the smaller tail.
    assert_eq!(ev("expcdf(2, 1, 0)"), 2.0 * ev("expcdf(2, 1, 1)"));
    assert_eq!(ev("logisticcdf(-2, 1, 1, 0)"), 2.0 * ev("logisticcdf(-2, 1, 1)"));
}

#[test]
fn names_for_the_same_function_agree() {
    for (a, b) in [
        ("invt(1.2, 7)", "tcdf(1.2, 7)"),
        ("invf(1.2, 7, 4)", "fcdf(1.2, 7, 4)"),
        ("ttable(0.8, 7)", "tinv(0.8, 7)"),
        ("ftable(0.8, 7, 4)", "finv(0.8, 7, 4)"),
        ("erfinv(0.3)", "inverf(0.3)"),
        ("cumul_normal(0.3)", "normcdf(0.3)"),
        ("cumul_normal_complem(0.3)", "normcdf(0.3, 1)"),
        ("log_gamma(7.5)", "gammaln(7.5)"),
        ("incomplete_gamma(2, 3)", "incgamma(2, 3)"),
        ("bessel_j0(2)", "j0(2)"),
        ("bessel_j1(2)", "jn(2, 1)"),
        ("bessel_y0(2)", "yn(2, 0)"),
        ("besselj(3, 2)", "jn(2, 3)"),
        ("bessely(3, 2)", "yn(2, 3)"),
        ("besseli(1, 2, 1)", "bessel_i1_scaled(2)"),
        ("besselk(0, 2)", "bessel_k0(2)"),
        ("besselk(0.75, 2)", "bessel_k_nu(2, 3)"),
        ("LANDAUCDF(1, 0, 1)", "landaucdf(1, 0, 1, 2)"),
        ("nctcdf(1, 5, 2, 100)", "nctcdf(1, 5, 2)"),
        ("prob(1.4)", "normcdf(1.4, 4)"),
    ] {
        near(a, ev(b), 1e-15);
    }
}

#[test]
fn inverses_undo_the_cumulative_functions() {
    for (inverse, cdf) in [
        ("norminv(P)", "normcdf(X)"),
        ("tinv(P, 3.5)", "tcdf(X, 3.5)"),
        ("chi2inv(P, 0.3)", "chi2cdf(X, 0.3)"),
        ("chi2inv(P, 2e7)", "chi2cdf(X, 2e7)"),
        ("gaminv(P, 40, 0.1)", "gamcdf(X, 40, 0.1)"),
        ("finv(P, 5, 0.7)", "fcdf(X, 5, 0.7)"),
        ("betainv(P, 0.4, 3)", "betacdf(X, 0.4, 3)"),
        ("logninv(P, 1, 0.3)", "logncdf(X, 1, 0.3)"),
        ("wblinv(P, 2, 0.8)", "wblcdf(X, 2, 0.8)"),
        ("expinv(P, 3)", "expcdf(X, 3)"),
        ("raylinv(P, 3)", "raylcdf(X, 3)"),
        ("logisticinv(P, -1, 3)", "logisticcdf(X, -1, 3)"),
        ("sevinv(P, -1, 3)", "sevcdf(X, -1, 3)"),
        ("levinv(P, -1, 3)", "levcdf(X, -1, 3)"),
        ("foldnorminv(P, 1, 2)", "foldnormcdf(X, 1, 2)"),
        ("landauinv(P, -1, 3)", "landaucdf(X, -1, 3)"),
        ("srangeinv(P, 12, 4)", "srangecdf(X, 12, 4)"),
    ] {
        for p in ["1e-6", "0.02", "0.5", "0.77", "0.999"] {
            let x = ev(&inverse.replace('P', p));
            let back = ev(&cdf.replace('X', &format!("({x})")));
            let p: f64 = p.parse().unwrap();
            // The point is good to the rounding of x, which a steep curve (a small spread at a large place) shows.
            assert!((back / p - 1.0).abs() < 1e-9, "{inverse} at {p}: {x}, back {back}");
        }
    }
}

#[test]
fn arguments_outside_the_stated_ranges_give_missing_values() {
    missing(&[
        "norminv(0)",
        "norminv(1)",
        "norminv(-0.1)",
        "tcdf(1, 0.5)",
        "tinv(0.5, 0)",
        "tinv(1, 4)",
        "chi2cdf(-1, 2)",
        "chi2cdf(1, 0)",
        "chi2inv(1, 3)",
        "gaminv(-0.1, 1, 1)",
        "gamcdf(1, 0, 1)",
        "gamcdf(1, 1, -1)",
        "gampdf(0, 1, 1)",
        "betacdf(1.1, 1, 1)",
        "betacdf(0.5, 0, 1)",
        "betainv(1.1, 1, 1)",
        "fcdf(-1, 2, 2)",
        "finv(1, 2, 2)",
        "logncdf(0, 0, 1)",
        "lognpdf(-1, 0, 1)",
        "logninv(0, 0, 1)",
        "wblcdf(-1, 1, 1)",
        "wblinv(1, 1, 1)",
        "expcdf(1, 0)",
        "exppdf(-1, 1)",
        "expinv(1, 1)",
        "raylcdf(1, 0)",
        "poisscdf(-1, 2)",
        "poisspdf(1, 0)",
        "binocdf(4, 3, 0.5)",
        "binocdf(1, 3, 0)",
        "hygecdf(1, 5, 4, 2)",
        "normpdf(0, 0, 0)",
        "cauchypdf(0, 0, -1)",
        "landaucdf(0, 0, 0)",
        "landauinv(0, 0, 1)",
        "srangecdf(0, 5, 3)",
        "srangecdf(1, 0.5, 3)",
        "srangecdf(1, 5, 1)",
        "srangeinv(1, 5, 3)",
        "ncchi2cdf(1, 0, 0)",
        "ncchi2cdf(1, 1, -1)",
        "ncbetacdf(2, 1, 1, 1)",
        "ncfcdf(0, 1, 1, 1)",
        "bivarnormcdf(0, 0, 1.01)",
        "erfinv(1)",
        "inverf(-1.1)",
        "erfcinv(0)",
        "gammaln(0)",
        "gammaln(-1.5)",
        "incgamma(0, 1)",
        "incbeta(2, 1, 1)",
        "y0(0)",
        "yn(-1, 2)",
        "besselk(1, 0)",
        "besselj(0.5, -1)",
        "besselj(1, 1, 2)",
        "bessel_i_nu(1, 4)",
        "bessel_i_nu(1, 0)",
        "kelvin_ker(0)",
        "exp_integral(0)",
        "cos_integral(0)",
        "real_polygamma(-2, 1)",
        "real_polygamma(1, 7)",
        "elliptic_integral_rc(-1, 1)",
        "elliptic_integral_rc(1, 0)",
        "elliptic_integral_rf(0, 0, 1)",
        "elliptic_integral_rd(1, 1, 0)",
        "elliptic_integral_rj(1, 1, 1, 0)",
        "jacobian_theta(5, 0, 0.5)",
        "jacobian_theta(1, 0, 1.5)",
        "lambertW(-0.4)",
        "lambertW(1, -1)",
        "lambertW(1, 1)",
    ]);
    // A missing argument, whichever it is.
    missing(&["normcdf(na())", "tcdf(1, na())", "betacdf(0.5, 1, 2, na())", "besselj(na(), 1)", "lambertW(1, na())"]);
}

#[test]
fn the_ends_of_the_ranges_have_their_values() {
    for (src, want) in [
        ("gamcdf(-1, 2, 1)", 0.0),
        ("gamcdf(-1, 2, 1, 1)", 1.0),
        ("expcdf(-1, 2)", 0.0),
        ("raylcdf(-1, 2)", 0.0),
        ("raylpdf(-1, 2)", 0.0),
        ("foldnormcdf(-1, 0, 1)", 0.0),
        ("loglogisticpdf(-1, 0, 1)", 0.0),
        ("chi2cdf(0, 3)", 0.0),
        ("fcdf(0, 3, 3)", 0.0),
        ("wblcdf(0, 3, 3)", 0.0),
        ("betacdf(0, 3, 3)", 0.0),
        ("betacdf(0, 3, 3, 1)", 1.0),
        ("chi2inv(0, 3)", 0.0),
        ("gaminv(0, 3, 1)", 0.0),
        ("finv(0, 3, 1)", 0.0),
        ("betainv(0, 3, 1)", 0.0),
        ("betainv(1, 3, 1)", 1.0),
        ("expinv(0, 3)", 0.0),
        ("raylinv(0, 3)", 0.0),
        ("exppdf(0, 3)", 3.0),
        ("betapdf(0, 1, 3)", 3.0),
        ("betapdf(1, 1, 3)", 0.0),
        ("binocdf(3, 3, 0.2)", 1.0),
        ("poisscdf(2, 0)", 1.0),
        ("hygecdf(3, 5, 10, 9)", 0.0),
        ("hygecdf(4, 5, 10, 9)", 0.5),
        ("hygecdf(7, 5, 10, 9)", 1.0),
        ("tcdf(0, 5)", 0.5),
        ("tinv(0.5, 5)", 0.0),
        ("norminv(0.5)", 0.0),
        ("bivarnormcdf(0, 0, 0)", 0.25),
        ("bivarnormcdf(0, 0, 1)", 0.5),
        ("bivarnormcdf(0, 0, -1)", 0.0),
        ("jn(0, 0)", 1.0),
        ("jn(0, 3)", 0.0),
        ("jn(0, 1)", 0.0),
        ("bessel_i0(0)", 1.0),
        ("besseli(2, 0)", 0.0),
        ("kelvin_ber(0)", 1.0),
        ("kelvin_bei(0)", 0.0),
        ("sin_integral(0)", 0.0),
        ("fresnel_c(0)", 0.0),
        ("lambertW(0)", 0.0),
        ("lambertW(0, 0, 1)", -1.0),
        ("jacobian_theta(3, 0.2, 0)", 1.0),
        ("erfcx(0)", 1.0),
        ("erfinv(0)", 0.0),
        ("elliptic_integral_rf(4, 4, 4)", 0.5),
        ("elliptic_integral_rj(4, 4, 4, 4)", 0.125),
    ] {
        let got = ev(src);
        assert!((got - want).abs() < 1e-15, "{src} = {got}, not {want}");
    }
}

/// A whole-number argument is cut toward zero.
#[test]
fn whole_number_arguments_are_cut() {
    for (a, b) in [
        ("binocdf(2.9, 7.9, 0.3)", "binocdf(2, 7, 0.3)"),
        ("poisscdf(2.9, 4)", "poisscdf(2, 4)"),
        ("poisspdf(2.9, 4)", "poisspdf(2, 4)"),
        ("hygecdf(1.9, 5.9, 10.9, 4.9)", "hygecdf(1, 5, 10, 4)"),
        ("normcdf(1, 1.9)", "normcdf(1, 1)"),
        ("jn(3, 2.9)", "jn(3, 2)"),
        ("srangecdf(3, 9, 4.9)", "srangecdf(3, 9, 4)"),
    ] {
        assert_eq!(ev(a), ev(b), "{a}");
    }
}

/// Sums and integrals that hold for every argument.
#[test]
fn distributions_agree_with_each_other() {
    // For two groups the studentized range is a two-sided t test.
    near("1 - srangecdf(3 * sqrt(2), 7, 2)", ev("tcdf(3, 7, 3)"), 1e-12);
    // Without non-centrality the non-central functions are the central ones.
    near("nctcdf(1.3, 6, 0)", ev("tcdf(1.3, 6)"), 1e-14);
    near("ncchi2cdf(3, 6, 0)", ev("chi2cdf(3, 6)"), 1e-15);
    near("ncbetacdf(0.3, 6, 2, 0)", ev("betacdf(0.3, 6, 2)"), 1e-15);
    near("ncfcdf(3, 6, 2, 0)", ev("fcdf(3, 6, 2)"), 1e-15);
    // Independent variables, and a very strong correlation.
    near("bivarnormcdf(0.3, -1, 0)", ev("normcdf(0.3) * normcdf(-1)"), 1e-15);
    near("bivarnormcdf(0.3, 0.8, 1 - 1e-14)", ev("normcdf(0.3)"), 1e-7);
    // A large mean, where series would need millions of terms.
    near("poisscdf(1e12, 1e12)", 0.500_000_265_961_5, 1e-9);
    near("tcdf(-3, 1e14)", ev("normcdf(-3)"), 1e-9);
    // A non-centrality far beyond the ordinary, by mpmath.
    near("nctcdf(1e5, 37.5, 1e5)", 0.469_281_401_361_736_35, 1e-12);
    near("ncchi2cdf(2, 2, 1e-15)", ev("chi2cdf(2, 2)"), 1e-14);
}

/// A tail below the smallest number beside a sharp peak once made the integral take millions of steps, so these took
/// minutes.
#[test]
fn the_studentized_range_ends_soon_for_any_size_of_its_arguments() {
    for src in [
        "srangecdf(60, 1e5, 4)",
        "srangecdf(100, 1e6, 3)",
        "srangecdf(200, 1e5, 4)",
        "srangecdf(100, 1e7, 2)",
        "srangecdf(270.2, 5442, 2)",
        "srangecdf(1e4, 1e15, 5)",
    ] {
        assert_eq!(ev(src), 1.0, "{src}");
    }
    assert_eq!(ev("srangecdf(0.05, 1e5, 200)"), 0.0);
    assert_eq!(ev("srangecdf(0.0068, 4912, 200)"), 0.0);
    // Two groups again, now far out: q = 1e-3 sqrt(2) and 30 sqrt(2).
    near("srangecdf(1e-3 * sqrt(2), 1e6, 2)", ev("tcdf(1e-3, 1e6, 4)"), 1e-12);
    near("srangecdf(30 * sqrt(2), 3, 2)", ev("tcdf(30, 3, 4)"), 1e-12);
}

/// `I` where order and argument are both so large that the sum would never end.
#[test]
fn the_modified_bessel_function_ends_for_any_size_of_its_arguments() {
    missing(&["besseli(1e17, 1e17)", "besseli(1e300, 1e300)", "besseli(1e13, 1.5e13)", "besseli(1e8, 1e13, 1)"]);
    // Far below the smallest number.
    for src in ["besseli(1e17, 1e17, 1)", "besseli(1e300, 1e300, 1)", "besseli(1e300, 2)"] {
        assert_eq!(ev(src), 0.0, "{src}");
    }
    // By the expansion for large orders with 40 digits, and by the one for large arguments.
    near("besseli(1e6, 1e11, 1)", 8.500_366_602_672_64e-9, 1e-10);
    near("besseli(2, 1e17, 1)", 1.261_566_261_010_08e-9, 1e-12);
}

/// Far out a density is 0, also where a power in it is too large for a number.
#[test]
fn densities_far_out_are_zero() {
    for src in [
        "wblpdf(100, 1, 200)",
        "wblpdf(20, 1, 240)",
        "wblpdf(1500, 1, 100)",
        "wblpdf(1e200, 1, 3)",
        "raylpdf(1e300, 1e-10)",
        "sevpdf(1e300, 0, 1e-10)",
        "levpdf(-1e300, 0, 1e-10)",
        "gampdf(1e300, 2, 1)",
    ] {
        assert_eq!(ev(src), 0.0, "{src}");
    }
    // By mpmath, on both sides of the place where the formula changes.
    near("wblpdf(26.3, 1, 2)", 2.107_829_879_216_062e-299, 1e-12);
    near("wblpdf(26.5, 1, 2)", 5.507_771_989_358_337e-304, 1e-12);
}

/// `wblinv` turns `wblcdf` round; the formula printed on its page does not for a shape other than 1.
#[test]
fn the_weibull_inverse_belongs_to_the_cumulative_function() {
    near("wblinv(wblcdf(1.7, 2, 3), 2, 3)", 1.7, 1e-14);
    near("wblinv(0.5, 2, 3)", 2.0 * 2f64.ln().cbrt(), 1e-15);
}

/// A wrong number of arguments is told by name, like that of every function.
#[test]
fn a_wrong_number_of_arguments_is_an_error() {
    for src in
        ["normcdf()", "normcdf(1, 2, 3)", "norminv(0.5, 0, 1)", "betacdf(1, 2)", "hygecdf(1, 2, 3)", "lambertW()"]
    {
        let e = Expr::parse(src).map(|e| e.eval(&SimpleHost::new()));
        let text = match e {
            Err(e) => e.to_string(),
            Ok(Err(e)) => e.to_string(),
            Ok(Ok(v)) => panic!("{src} = {v}"),
        };
        assert!(text.to_lowercase().contains(&src[..src.find('(').unwrap()].to_lowercase()), "{src}: {text}");
    }
}

/// `y0` and `y1` are parameters of many fitting functions; without parentheses the name stays a variable.
#[test]
fn a_variable_may_have_the_name_of_a_function() {
    let host = SimpleHost::new().var("y0", 2.0).var("prob", 3.0);
    assert_eq!(Expr::parse("y0 + prob").unwrap().eval(&host).unwrap(), 5.0);
    assert_eq!(Expr::parse("y0 + y0(1) - y0(1)").unwrap().eval(&host).unwrap(), 2.0);
}
