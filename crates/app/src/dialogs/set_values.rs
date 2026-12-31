//! The "Set Values" window (Origin's Set Column Values): fill a column from a formula over the
//! other columns of its sheet. Layout as Origin: a text menu line, the row range, the
//! `Col(X)=` label with column navigation, the formula box, Recalculate with OK / Cancel / Apply,
//! and a collapsible "Before Formula Scripts" box. With several columns it is Set Multiple Columns
//! Values: one formula for all of them, where `j` is the column position (T53).

use crate::buttons::{PushButton as _, push};
use argos_core::{ColumnId, Document, Project, RecalcMode};
use eframe::egui::{self, RichText};

/// One entry of the Function menu: the name, the arguments as typed, a one-line description in
/// Argos's own words, and an example that the tests evaluate.
pub struct FuncInfo {
    pub name: &'static str,
    pub args: &'static str,
    pub about: &'static str,
    pub example: &'static str,
}

const fn f(name: &'static str, args: &'static str, about: &'static str, example: &'static str) -> FuncInfo {
    FuncInfo { name, args, about, example }
}

/// The functions of `argos-expr`, grouped as the Function menu shows them.
pub const FUNCTIONS: &[(&str, &[FuncInfo])] = &[
    (
        "Math",
        &[
            f("abs", "x", "Absolute value.", "abs(-2)"),
            f("sqrt", "x", "Square root; negative input gives a missing value.", "sqrt(4)"),
            f("sqr", "x", "Square of x.", "sqr(3)"),
            f("exp", "x", "e raised to x.", "exp(1)"),
            f("ln", "x", "Natural logarithm.", "ln(2)"),
            f("log", "x", "Logarithm to base 10.", "log(100)"),
            f("log2", "x", "Logarithm to base 2.", "log2(8)"),
            f("pow", "a, b", "a to the power b, the same as a^b.", "pow(2, 3)"),
            f("expm1", "x", "exp(x) - 1, exact also for a small x.", "expm1(0.001)"),
            f("ln1p", "x", "ln(1 + x), exact also for a small x.", "ln1p(0.001)"),
            f("mod", "n, m", "Remainder of whole numbers with the sign of n.", "mod(7, 3)"),
            f("mod2", "n, m", "Remainder of whole numbers with the sign of m, as Excel's MOD.", "mod2(-7, 3)"),
            f("rmod", "a, b", "Remainder of a / b with the sign of a.", "rmod(4.5, 2)"),
            f("rmod2", "a, b", "Remainder of a / b with the sign of b.", "rmod2(-4.5, 2)"),
            f("gcd", "n1, n2, ...", "Greatest common divisor of two or more whole numbers.", "gcd(48, 180)"),
            f("fact", "n", "Factorial of the whole part of n.", "fact(5)"),
            f("factdouble", "n", "Double factorial, n (n-2) (n-4) ...; n up to 299.", "factdouble(7)"),
            f("combine", "n, k", "Combinations: ways to choose k of n.", "combine(4, 2)"),
            f("combina", "n, k", "Combinations of k of n with repetition.", "combina(4, 2)"),
            f("permut", "n, k", "Permutations: ordered choices of k of n.", "permut(4, 2)"),
            f("permutationa", "n, k", "Permutations of k of n with repetition, n^k.", "permutationa(4, 2)"),
            f("distance", "x1, y1, x2, y2", "Euclidean distance between two points.", "distance(0, 0, 3, 4)"),
            f(
                "distance3d",
                "x1, y1, z1, x2, y2, z2",
                "Euclidean distance between two points in space.",
                "distance3d(1, 1, 1, 3, 3, 3)",
            ),
            f(
                "haversinedistance",
                "lon1, lat1, lon2, lat2, r, degree",
                "Great-circle distance on a sphere of radius r; degree 0 reads the angles in radians.",
                "haversinedistance(120, 30, 0, -60, 5000)",
            ),
        ],
    ),
    (
        "Trigonometric",
        &[
            f("sin", "x", "Sine, x in radians.", "sin(1)"),
            f("cos", "x", "Cosine, x in radians.", "cos(1)"),
            f("tan", "x", "Tangent, x in radians.", "tan(1)"),
            f("asin", "x", "Inverse sine, result in radians.", "asin(0.5)"),
            f("acos", "x", "Inverse cosine, result in radians.", "acos(0.5)"),
            f("atan", "x", "Inverse tangent, result in radians.", "atan(1)"),
            f("atan2", "y, x", "Angle of the point (x, y) in radians.", "atan2(1, 1)"),
            f("cot", "x", "Cotangent, x in radians.", "cot(1)"),
            f("secant", "x", "Secant, 1 / cos(x), x in radians.", "secant(1)"),
            f("csc", "x", "Cosecant, 1 / sin(x), x in radians.", "csc(1)"),
            f("acot", "x", "Inverse cotangent, from 0 to pi.", "acot(1)"),
            f("asec", "x", "Inverse secant, from 0 to pi; |x| is 1 or more.", "asec(2)"),
            f("acsc", "x", "Inverse cosecant, from -pi/2 to pi/2; |x| is 1 or more.", "acsc(2)"),
            f("sinh", "x", "Hyperbolic sine.", "sinh(1)"),
            f("cosh", "x", "Hyperbolic cosine.", "cosh(1)"),
            f("tanh", "x", "Hyperbolic tangent.", "tanh(1)"),
            f("asinh", "x", "Inverse hyperbolic sine.", "asinh(1)"),
            f("acosh", "x", "Inverse hyperbolic cosine.", "acosh(2)"),
            f("atanh", "x", "Inverse hyperbolic tangent.", "atanh(0.5)"),
            f("coth", "x", "Hyperbolic cotangent.", "coth(1)"),
            f("sech", "x", "Hyperbolic secant.", "sech(1)"),
            f("csch", "x", "Hyperbolic cosecant.", "csch(1)"),
            f("acoth", "x", "Inverse hyperbolic cotangent; |x| above 1.", "acoth(2)"),
            f("asech", "x", "Inverse hyperbolic secant; x above 0 and up to 1.", "asech(0.5)"),
            f("acsch", "x", "Inverse hyperbolic cosecant.", "acsch(1)"),
            f("angle", "x, y", "Angle of the point (x, y) from the X axis, 0 to 2 pi.", "angle(1, 1)"),
            f(
                "angleint1",
                "x1, y1, x2, y2, unit, direction",
                "Angle between the line through two points and the X axis; unit 1 gives degrees, direction 1 a full turn.",
                "angleint1(1, 1, 3, 3, 1)",
            ),
            f(
                "angleint2",
                "x1, y1, x2, y2, x3, y3, x4, y4, unit, direction",
                "Angle from the line through the first two points to the line through the last two; unit 1 gives degrees.",
                "angleint2(0, 0, 1, 0, 0, 0, 1, 1, 1)",
            ),
            f("degrees", "x", "Radians to degrees.", "degrees(1)"),
            f("radians", "x", "Degrees to radians.", "radians(90)"),
        ],
    ),
    (
        "Rounding and sign",
        &[
            f("int", "x", "Whole part, cutting toward zero.", "int(2.7)"),
            f("nint", "x", "Nearest whole number, halves away from zero.", "nint(2.5)"),
            f(
                "round",
                "x, digits",
                "Round to a number of decimal digits, halves away from zero as in Excel.",
                "round(2.345, 2)",
            ),
            f("prec", "x, digits", "Round to a number of significant digits.", "prec(1234567, 3)"),
            f("floor", "x, sig", "Largest multiple of sig (1 when left out) not above x.", "floor(2.7)"),
            f("ceil", "x, sig", "Smallest multiple of sig (1 when left out) not below x.", "ceil(2.9714, 2)"),
            f("frac", "x", "Fractional part, with the sign of x.", "frac(3.1415)"),
            f("sign", "x", "-1, 0 or 1 by the sign of x.", "sign(-3)"),
            f("heaviside", "x", "1 when x is zero or more, else 0.", "heaviside(1)"),
        ],
    ),
    (
        "Special",
        &[
            f("erf", "x", "Error function.", "erf(1)"),
            f("erfc", "x", "Complementary error function.", "erfc(1)"),
            f("erfcx", "x", "exp(x^2) erfc(x), the scaled complementary error function.", "erfcx(1)"),
            f("erfi", "x", "Imaginary error function.", "erfi(1)"),
            f("erfinv", "x", "Inverse error function.", "erfinv(0.5)"),
            f("inverf", "x", "Same as erfinv.", "inverf(0.5)"),
            f("erfcinv", "x", "Inverse complementary error function.", "erfcinv(0.5)"),
            f("prob", "x", "Probability that a standard normal number is between -x and x.", "prob(1.8)"),
            f("invprob", "p", "Inverse of prob.", "invprob(0.95)"),
            f("cumul_normal", "x", "Standard normal probability below x.", "cumul_normal(1)"),
            f("cumul_normal_complem", "x", "Standard normal probability above x.", "cumul_normal_complem(1)"),
            f("gamma", "x", "Gamma function.", "gamma(5)"),
            f("lgamma", "x", "Logarithm of the absolute gamma function.", "lgamma(5)"),
            f("gammaln", "x", "Logarithm of the gamma function for x above 0.", "gammaln(5)"),
            f("log_gamma", "x", "Same as gammaln.", "log_gamma(5)"),
            f(
                "real_polygamma",
                "x, k",
                "Derivative number k (0 to 6) of the digamma function.",
                "real_polygamma(1, 0)",
            ),
            f("incgamma", "a, x", "Regularized lower incomplete gamma function.", "incgamma(1, 5)"),
            f("incomplete_gamma", "a, x", "Same as incgamma.", "incomplete_gamma(1, 5)"),
            f("beta", "a, b", "Beta function.", "beta(2, 3)"),
            f("incbeta", "x, a, b", "Regularized incomplete beta function.", "incbeta(0.5, 2, 2)"),
            f("incf", "x, m, n", "F probability above x.", "incf(0.5, 1, 2)"),
            f("j0", "x", "Bessel function of the first kind, order 0.", "j0(1)"),
            f("j1", "x", "Bessel function of the first kind, order 1.", "j1(1)"),
            f("jn", "x, n", "Bessel function of the first kind, order n.", "jn(5, 2)"),
            f("y0", "x", "Bessel function of the second kind, order 0.", "y0(1)"),
            f("y1", "x", "Bessel function of the second kind, order 1.", "y1(1)"),
            f("yn", "x, n", "Bessel function of the second kind, order n.", "yn(5, 3)"),
            f("besselj", "nu, x", "Bessel function of the first kind of a real order nu.", "besselj(0.5, 1)"),
            f("bessely", "nu, x", "Bessel function of the second kind of a real order nu.", "bessely(0.5, 1)"),
            f(
                "besseli",
                "nu, x, scale",
                "Modified Bessel function of the first kind; scale 1 multiplies by exp(-|x|).",
                "besseli(0.5, 1)",
            ),
            f(
                "besselk",
                "nu, x, scale",
                "Modified Bessel function of the second kind; scale 1 multiplies by exp(x).",
                "besselk(0.5, 1)",
            ),
            f("bessel_j0", "x", "Same as j0.", "bessel_j0(1)"),
            f("bessel_j1", "x", "Same as j1.", "bessel_j1(1)"),
            f("bessel_y0", "x", "Same as y0.", "bessel_y0(1)"),
            f("bessel_y1", "x", "Same as y1.", "bessel_y1(1)"),
            f("bessel_i0", "x", "Modified Bessel function of the first kind, order 0.", "bessel_i0(1)"),
            f("bessel_i0_scaled", "x", "exp(-|x|) bessel_i0(x).", "bessel_i0_scaled(1)"),
            f("bessel_i1", "x", "Modified Bessel function of the first kind, order 1.", "bessel_i1(1)"),
            f("bessel_i1_scaled", "x", "exp(-|x|) bessel_i1(x).", "bessel_i1_scaled(1)"),
            f(
                "bessel_i_nu",
                "x, nu",
                "Modified Bessel function of the first kind, order nu/4; nu is 1, 2, 3 or the negative of it.",
                "bessel_i_nu(1, 2)",
            ),
            f("bessel_i_nu_scaled", "x, nu", "exp(-x) bessel_i_nu(x, nu).", "bessel_i_nu_scaled(1, 2)"),
            f("bessel_k0", "x", "Modified Bessel function of the second kind, order 0.", "bessel_k0(1)"),
            f("bessel_k0_scaled", "x", "exp(x) bessel_k0(x).", "bessel_k0_scaled(1)"),
            f("bessel_k1", "x", "Modified Bessel function of the second kind, order 1.", "bessel_k1(1)"),
            f("bessel_k1_scaled", "x", "exp(x) bessel_k1(x).", "bessel_k1_scaled(1)"),
            f(
                "bessel_k_nu",
                "x, nu",
                "Modified Bessel function of the second kind, order nu/4; nu is 1, 2, 3 or the negative of it.",
                "bessel_k_nu(1, 2)",
            ),
            f("bessel_k_nu_scaled", "x, nu", "exp(x) bessel_k_nu(x, nu).", "bessel_k_nu_scaled(1, 2)"),
            f("airy_ai", "x", "Airy function Ai.", "airy_ai(1)"),
            f("airy_ai_deriv", "x", "Derivative of the Airy function Ai.", "airy_ai_deriv(1)"),
            f("airy_bi", "x", "Airy function Bi.", "airy_bi(1)"),
            f("airy_bi_deriv", "x", "Derivative of the Airy function Bi.", "airy_bi_deriv(1)"),
            f("kelvin_ber", "x", "Kelvin function ber.", "kelvin_ber(1)"),
            f("kelvin_bei", "x", "Kelvin function bei.", "kelvin_bei(1)"),
            f("kelvin_ker", "x", "Kelvin function ker.", "kelvin_ker(1)"),
            f("kelvin_kei", "x", "Kelvin function kei.", "kelvin_kei(1)"),
            f("exp_integral", "x", "Exponential integral E1.", "exp_integral(1)"),
            f("cos_integral", "x", "Cosine integral.", "cos_integral(1)"),
            f("sin_integral", "x", "Sine integral.", "sin_integral(1)"),
            f("fresnel_c", "x", "Fresnel integral C.", "fresnel_c(1)"),
            f("fresnel_s", "x", "Fresnel integral S.", "fresnel_s(1)"),
            f("elliptic_integral_rc", "x, y", "Carlson's elliptic integral RC.", "elliptic_integral_rc(1, 2)"),
            f(
                "elliptic_integral_rd",
                "x, y, z",
                "Carlson's elliptic integral RD, of the second kind.",
                "elliptic_integral_rd(1, 2, 3)",
            ),
            f(
                "elliptic_integral_rf",
                "x, y, z",
                "Carlson's elliptic integral RF, of the first kind.",
                "elliptic_integral_rf(1, 2, 3)",
            ),
            f(
                "elliptic_integral_rj",
                "x, y, z, r",
                "Carlson's elliptic integral RJ, of the third kind.",
                "elliptic_integral_rj(1, 2, 3, 4)",
            ),
            f(
                "jacobian_theta",
                "k, x, q",
                "Jacobi's theta function number k (0 to 4) at x with the period 1.",
                "jacobian_theta(3, 0.2, 0.1)",
            ),
            f(
                "lambertW",
                "x, branch, offset",
                "Lambert W, the inverse of w exp(w); branch 0 or -1; offset 1 counts x from -1/e.",
                "lambertW(1)",
            ),
        ],
    ),
    (
        "Cumulative distribution",
        &[
            f(
                "normcdf",
                "x, tail",
                "Standard normal probability below x; tail 1 gives the upper tail, 3 both tails, 4 the middle.",
                "normcdf(1.96)",
            ),
            f(
                "tcdf",
                "t, df, tail",
                "Student's t probability below t; tail 1 gives the upper tail, 3 both tails, 4 the middle.",
                "tcdf(2, 10)",
            ),
            f(
                "chi2cdf",
                "x, df, tail",
                "Chi-square probability below x; tail 1 gives the upper tail.",
                "chi2cdf(3, 2)",
            ),
            f("fcdf", "f, ndf, ddf, tail", "F probability below f; tail 1 gives the upper tail.", "fcdf(3, 2, 10)"),
            f(
                "betacdf",
                "x, a, b, tail",
                "Beta probability below x; tail 1 gives the upper tail.",
                "betacdf(0.5, 2, 3)",
            ),
            f(
                "gamcdf",
                "x, a, b, tail",
                "Gamma probability below x for the shape a and the scale b; tail 1 gives the upper tail.",
                "gamcdf(3, 2, 1)",
            ),
            f(
                "logncdf",
                "x, mu, sigma, tail",
                "Lognormal probability below x; tail 1 gives the upper tail, 3 both tails, 4 the middle.",
                "logncdf(2, 0, 1)",
            ),
            f(
                "expcdf",
                "x, lambda, tail",
                "Exponential probability below x for the rate lambda; tail 1 gives the upper tail, 0 twice the smaller one.",
                "expcdf(1, 2)",
            ),
            f("wblcdf", "x, a, b", "Weibull probability below x for the scale a and the shape b.", "wblcdf(1, 2, 1.5)"),
            f(
                "raylcdf",
                "x, b, tail",
                "Rayleigh probability below x; tail 1 gives the upper tail, 0 twice the smaller one.",
                "raylcdf(1, 2)",
            ),
            f(
                "logisticcdf",
                "x, mu, sigma, tail",
                "Logistic probability below x; tail 1 gives the upper tail, 0 twice the smaller one.",
                "logisticcdf(1, 0, 1)",
            ),
            f(
                "sevcdf",
                "x, mu, sigma, tail",
                "Smallest extreme value probability below x; tail 1 gives the upper tail, 0 twice the smaller one.",
                "sevcdf(1, 0, 1)",
            ),
            f(
                "levcdf",
                "x, mu, sigma, tail",
                "Largest extreme value probability below x; tail 1 gives the upper tail, 0 twice the smaller one.",
                "levcdf(1, 0, 1)",
            ),
            f(
                "landaucdf",
                "x, mu, sigma, tail",
                "Landau probability below x; tail 1 gives the upper tail.",
                "landaucdf(3, 1, 2)",
            ),
            f("foldnormcdf", "x, mu, sigma", "Folded normal probability below x.", "foldnormcdf(1, 0, 1)"),
            f("binocdf", "k, n, p", "Binomial probability of at most k successes in n trials.", "binocdf(2, 10, 0.3)"),
            f("poisscdf", "k, lambda", "Poisson probability of at most k events at the mean lambda.", "poisscdf(2, 3)"),
            f(
                "hygecdf",
                "k, m, n, l",
                "Hypergeometric probability of at most k of the m marked ones in l drawn from n.",
                "hygecdf(1, 5, 20, 4)",
            ),
            f(
                "srangecdf",
                "q, v, group",
                "Studentized range probability below q for v degrees of freedom and a number of groups.",
                "srangecdf(3.5, 20, 3)",
            ),
            f(
                "bivarnormcdf",
                "x, y, corre",
                "Probability that two standard normal numbers with a correlation are below x and y.",
                "bivarnormcdf(1, 0, 0.5)",
            ),
            f("nctcdf", "t, df, delta", "Non-central t probability below t.", "nctcdf(2, 10, 1)"),
            f("ncchi2cdf", "x, f, lambda", "Non-central chi-square probability below x.", "ncchi2cdf(3, 2, 1)"),
            f("ncbetacdf", "x, a, b, lambda", "Non-central beta probability below x.", "ncbetacdf(0.5, 2, 3, 1)"),
            f("ncfcdf", "f, df1, df2, lambda", "Non-central F probability below f.", "ncfcdf(3, 2, 10, 1)"),
            f("invt", "t, df", "Student's t probability below t, an older name of tcdf.", "invt(1.753, 15)"),
            f("invf", "f, m, n", "F probability below f, an older name of fcdf.", "invf(3.682, 2, 15)"),
        ],
    ),
    (
        "Probability density",
        &[
            f(
                "ksdensity",
                "x, vX, w",
                "Gaussian kernel density estimate at x of the values vX with the width w.",
                "ksdensity(2, col(A), 1)",
            ),
            f(
                "ks2density",
                "x, y, vX, vY, wx, wy",
                "Two-dimensional Gaussian kernel density at (x, y) of the pairs vX, vY with the widths wx and wy.",
                "ks2density(2, 2, col(A), col(A), 1, 1)",
            ),
            f("normpdf", "x, mu, sigma", "Normal density.", "normpdf(0, 0, 1)"),
            f("lognpdf", "x, mu, sigma", "Lognormal density.", "lognpdf(1, 0, 1)"),
            f("foldnormpdf", "x, mu, sigma", "Folded normal density.", "foldnormpdf(1, 0, 1)"),
            f("exppdf", "x, lambda", "Exponential density for the rate lambda.", "exppdf(1, 2)"),
            f("gampdf", "x, a, b", "Gamma density for the shape a and the scale b.", "gampdf(3, 2, 1)"),
            f("betapdf", "x, a, b", "Beta density.", "betapdf(0.5, 2, 3)"),
            f("wblpdf", "x, a, b", "Weibull density for the scale a and the shape b.", "wblpdf(1, 2, 1.5)"),
            f("raylpdf", "x, b", "Rayleigh density.", "raylpdf(1, 2)"),
            f(
                "cauchypdf",
                "x, a, b",
                "Cauchy (Lorentz) density with the center a and the half width b.",
                "cauchypdf(0, 0, 1)",
            ),
            f("lappdf", "x, mu, b", "Laplace density.", "lappdf(1, 0, 1)"),
            f("logisticpdf", "x, mu, sigma", "Logistic density.", "logisticpdf(1, 0, 1)"),
            f(
                "loglogisticpdf",
                "x, mu, sigma",
                "Log-logistic density; ln(x) is logistic with mu and sigma.",
                "loglogisticpdf(1, 0, 1)",
            ),
            f("sevpdf", "x, mu, sigma", "Smallest extreme value density.", "sevpdf(1, 0, 1)"),
            f("levpdf", "x, mu, sigma", "Largest extreme value density.", "levpdf(1, 0, 1)"),
            f("landaupdf", "x, mu, sigma", "Landau density.", "landaupdf(3, 1, 2)"),
            f(
                "binopdf",
                "x, nt, p",
                "Binomial probability of exactly x successes in nt trials.",
                "binopdf(2, 10, 0.3)",
            ),
            f("poisspdf", "x, lambda", "Poisson probability of exactly x events at the mean lambda.", "poisspdf(2, 3)"),
        ],
    ),
    (
        "Inverse distribution",
        &[
            f("norminv", "p", "Standard normal point with the probability p below it.", "norminv(0.975)"),
            f("tinv", "p, df", "Student's t point with the probability p below it.", "tinv(0.975, 10)"),
            f("chi2inv", "p, df", "Chi-square point with the probability p below it.", "chi2inv(0.95, 2)"),
            f("finv", "p, ndf, ddf", "F point with the probability p below it.", "finv(0.95, 2, 10)"),
            f("betainv", "p, a, b", "Beta point with the probability p below it.", "betainv(0.5, 2, 3)"),
            f("gaminv", "p, a, b", "Gamma point with the probability p below it.", "gaminv(0.5, 2, 1)"),
            f("logninv", "p, mu, sigma", "Lognormal point with the probability p below it.", "logninv(0.5, 0, 1)"),
            f("expinv", "p, lambda", "Exponential point with the probability p below it.", "expinv(0.5, 2)"),
            f("wblinv", "p, a, b", "Weibull point with the probability p below it.", "wblinv(0.5, 2, 1.5)"),
            f("raylinv", "p, b", "Rayleigh point with the probability p below it.", "raylinv(0.5, 2)"),
            f(
                "logisticinv",
                "p, mu, sigma",
                "Logistic point with the probability p below it.",
                "logisticinv(0.7, 0, 1)",
            ),
            f(
                "sevinv",
                "p, mu, sigma",
                "Smallest extreme value point with the probability p below it.",
                "sevinv(0.5, 0, 1)",
            ),
            f(
                "levinv",
                "p, mu, sigma",
                "Largest extreme value point with the probability p below it.",
                "levinv(0.5, 0, 1)",
            ),
            f(
                "foldnorminv",
                "p, mu, sigma",
                "Folded normal point with the probability p below it.",
                "foldnorminv(0.5, 0, 1)",
            ),
            f("landauinv", "p, mu, sigma", "Landau point with the probability p below it.", "landauinv(0.2, 1, 2)"),
            f(
                "srangeinv",
                "p, v, group",
                "Studentized range point with the probability p below it.",
                "srangeinv(0.95, 20, 3)",
            ),
            f("ttable", "p, df", "Student's t point, an older name of tinv.", "ttable(0.95, 15)"),
            f("ftable", "p, m, n", "F point, an older name of finv.", "ftable(0.95, 2, 15)"),
        ],
    ),
    (
        "Logical and missing",
        &[
            f("ifelse", "c, a, b", "a where the condition c is true, else b.", "ifelse(1, 2, 3)"),
            f("if", "c, a, b", "Same as ifelse; b may be left out.", "if(0, 2, 3)"),
            f(
                "ifs",
                "c1, v1, c2, v2, ...",
                "The value of the first condition that is true; 1 as the last condition gives a default.",
                "ifs(col(A) > 2, \"high\", 1, \"low\")$",
            ),
            f(
                "switch",
                "x, v1, r1, ..., default",
                "The result of the value that x equals, else the default.",
                "switch(col(A), 1, \"one\", 2, \"two\", \"more\")$",
            ),
            f("ifna", "v, other", "v, or other when v is missing.", "ifna(col(A) / 0, -1)"),
            f("iferror", "v, other", "The same as ifna.", "iferror(col(A) / 0, \"invalid\")$"),
            f("na", "", "A missing value.", "na()"),
            f("isna", "x", "1 when x is missing, else 0.", "isna(1)"),
            f("min", "a, b, ...", "Smallest of two or more numbers.", "min(1, 2)"),
            f("max", "a, b, ...", "Largest of two or more numbers.", "max(1, 2)"),
            f("xor", "a, b", "1 when exactly one of the two is true.", "xor(1 > 0, 7 < 2)"),
            f("bitand", "a, b", "Bitwise AND of two whole numbers.", "bitand(1, 7)"),
            f("bitor", "a, b", "Bitwise OR of two whole numbers.", "bitor(1, 7)"),
            f("bitxor", "a, b", "Bitwise XOR of two whole numbers.", "bitxor(1, 7)"),
            f("bitlshift", "n, bits", "n shifted left by a number of bits.", "bitlshift(10, 4)"),
            f("bitrshift", "n, bits", "n shifted right by a number of bits.", "bitrshift(100, 2)"),
        ],
    ),
    (
        "Conversion",
        &[
            f(
                "convert",
                "x, from, to",
                "x in another unit, such as \"ft\", \"kJ\", \"C\" or \"mmHg\"; -1 when the units do not match.",
                "convert(1, \"ft\", \"m\")",
            ),
            f(
                "base",
                "n, radix, length",
                "Whole number as text in base 2 to 36, with zeros in front up to length.",
                "base(34, 2)$",
            ),
            f("decimal", "s, radix", "Number whose digits in base 2 to 36 are the text s.", "decimal(\"1F\", 16)"),
            f("dec2bin", "n", "Binary digits of n from -512 to 511.", "dec2bin(9)$"),
            f("bin2dec", "s", "Number of up to 10 binary digits; the first of 10 is the sign.", "bin2dec(1001)"),
            f("dec2hex", "n, places", "Hexadecimal digits of n, with zeros in front up to places.", "dec2hex(255, 4)$"),
            f("hex2dec", "s", "Number of hexadecimal digits, with or without 0x.", "hex2dec(\"2B\")"),
        ],
    ),
    (
        "Statistics",
        &[
            f("mean", "col(A)", "Mean of a column or a row range, such as col(A)[1:10].", "mean(col(A))"),
            f("sum", "col(A)", "Running sum down the column, as in Origin (same as cumsum).", "sum(col(A))"),
            f("total", "col(A)", "Total of a column or a row range.", "total(col(A))"),
            f("product", "col(A)", "Product of the values of a column or a row range.", "product(col(A))"),
            f("median", "col(A), method", "Median; method 0 to 5 is the quantile rule.", "median(col(A))"),
            f("sd", "col(A)", "Sample standard deviation (n - 1).", "sd(col(A))"),
            f("stddev", "col(A)", "Same as sd.", "stddev(col(A))"),
            f("stddevp", "col(A)", "Population standard deviation (n).", "stddevp(col(A))"),
            f("var", "col(A)", "Sample variance.", "var(col(A))"),
            f("sem", "col(A)", "Standard error of the mean.", "sem(col(A))"),
            f(
                "count",
                "col(A), n",
                "Rows of the column (n 0), values (1, 3) or missing cells (2); -1 for another n.",
                "count(col(A))",
            ),
            f("first", "col(A)", "First value of the column.", "first(col(A))"),
            f("last", "col(A)", "Last value of the column.", "last(col(A))"),
        ],
    ),
    (
        "Column statistics",
        &[
            f("average", "col(A)", "Mean of a column, the same as mean.", "average(col(A))"),
            f("stdev.s", "col(A)", "Sample standard deviation, the same as sd.", "stdev.s(col(A))"),
            f("stdev.p", "col(A)", "Population standard deviation, the same as stddevp.", "stdev.p(col(A))"),
            f(
                "kernelwidth",
                "col(A)",
                "Bandwidth 0.9 s n^(-1/5) of a Gaussian kernel density, s the smaller of the SD and IQR / 1.349.",
                "kernelwidth(col(A))",
            ),
            f("skew", "col(A)", "Sample skewness.", "skew(col(A))"),
            f("kurt", "col(A)", "Sample excess kurtosis.", "kurt(col(A))"),
            f("geomean", "col(A)", "Geometric mean of positive values.", "geomean(col(A))"),
            f("geosd", "col(A)", "Geometric standard deviation of positive values.", "geosd(col(A))"),
            f("harmean", "col(A)", "Harmonic mean of positive values.", "harmean(col(A))"),
            f("mad", "col(A)", "Mean absolute deviation from the mean.", "mad(col(A))"),
            f("mode", "col(A)", "Most frequent value; the smallest of several.", "mode(col(A))"),
            f(
                "percentile",
                "col(A), p",
                "Percentile p (0 to 100); a column of percentages gives a column.",
                "percentile(col(A), 90)",
            ),
            f("lcl", "col(A), level", "Lower confidence limit of the mean; level 0.95 unless given.", "lcl(col(A))"),
            f("ucl", "col(A), level", "Upper confidence limit of the mean.", "ucl(col(A), 0.9)"),
            f(
                "confidence",
                "alpha, sd, n, dist",
                "Half width of a confidence interval; dist 1 normal, 2 t.",
                "confidence(0.05, 1.5, 100)",
            ),
            f("ss", "col(A), ref", "Sum of squared differences from the mean, a number or a column.", "ss(col(A))"),
            f("sumsq", "col(A), ...", "Sum of the squares of one or more columns.", "sumsq(col(A))"),
            f(
                "sumproduct",
                "col(A), col(B), ...",
                "Sum of the products row by row; missing counts as 0.",
                "sumproduct(col(A), col(A))",
            ),
            f("rms", "col(A)", "Root mean square.", "rms(col(A))"),
            f("correl", "col(A), col(B)", "Correlation coefficient of two columns.", "correl(col(A), col(A))"),
            f("cov", "col(A), col(B)", "Sample covariance of two columns.", "cov(col(A), col(A))"),
            f("slope", "col(X), col(Y)", "Slope of the straight line of Y on X.", "slope(col(A), col(A))"),
            f("intercept", "col(X), col(Y)", "Intercept of that line.", "intercept(col(A), col(A))"),
            f(
                "forecast",
                "x, col(X), col(Y)",
                "Y of that line at x, a number or a column.",
                "forecast(i, col(A), col(A))",
            ),
            f("mae", "col(obs), col(pred)", "Mean absolute error.", "mae(col(A), col(A))"),
            f("mbe", "col(obs), col(pred)", "Mean of predicted minus observed.", "mbe(col(A), col(A))"),
            f("rmse", "col(obs), col(pred)", "Root mean square error.", "rmse(col(A), col(A))"),
            f(
                "countif",
                "col(A), \"condition\"",
                "Number of values that meet the condition, such as \">5\".",
                "countif(col(A), \">1\")",
            ),
            f(
                "sumif",
                "col(A), \"condition\"",
                "Sum of the values that meet the condition.",
                "sumif(col(A), \"col(A)>1\")",
            ),
            f(
                "averageif",
                "col(A), \"condition\"",
                "Mean of the values that meet the condition.",
                "averageif(col(A), \">1\")",
            ),
            f("maxifs", "col(A), \"condition\"", "Largest value that meets the condition.", "maxifs(col(A), \"<3\")"),
            f("minifs", "col(A), \"condition\"", "Smallest value that meets the condition.", "minifs(col(A), \">1\")"),
        ],
    ),
    (
        "Moving and grouped",
        &[
            f(
                "ave",
                "col(A), size, stats",
                "One value per group of rows: 1 mean, 2 sd, 3 se, 4 min, 5 max, 6 median, 7 sum, 8 rms.",
                "ave(col(A), 2)",
            ),
            f(
                "movavg",
                "col(A), back, forward, missing",
                "Mean of the rows i-back to i+forward.",
                "movavg(col(A), 1, 1)",
            ),
            f("movrms", "col(A), back, forward, missing", "Root mean square of a moving window.", "movrms(col(A), 1)"),
            f(
                "movslope",
                "col(X), col(Y), width",
                "Slope in a centred window; without width, of all the data.",
                "movslope(col(A), col(A), 3)",
            ),
            f(
                "movcoef",
                "col(A), col(B), back, forward, missing",
                "Correlation in a moving window.",
                "movcoef(col(A), col(A), 2, 0)",
            ),
            f(
                "emovavg",
                "col(A), n, method",
                "Exponential moving average; method 1 starts at row 1.",
                "emovavg(col(A), 2)",
            ),
            f("mmovavg", "col(A), n", "Modified moving average from row n.", "mmovavg(col(A), 2)"),
            f("tmovavg", "col(A), n, missing", "Triangular moving average.", "tmovavg(col(A), 3)"),
            f(
                "wmovavg",
                "col(A), col(weights)",
                "Weighted moving average of as many rows as there are weights.",
                "wmovavg(col(A), col(A))",
            ),
        ],
    ),
    (
        "Lookup and order",
        &[
            f(
                "index",
                "x, col(A), ctrl",
                "Row of x (a number or a column) in a monotonic column: 0 closest, 1 before, 2 after.",
                "index(2, col(A))",
            ),
            f(
                "list",
                "x, col(A)",
                "First row equal to x (a number or a column), 0 when there is none.",
                "list(2, col(A))",
            ),
            f(
                "table",
                "col(X), col(Y), x, option",
                "Y at x (number or column): -1 interpolated, 0 from the left, 1 from the right, 2 closest.",
                "table(col(A), col(A), 1.5)",
            ),
            f(
                "interp",
                "x, col(X), col(Y), 0, 1, 0, extrap",
                "Linear interpolation at x (number or column); extrap 0 end lines, 1 missing, 2 end value.",
                "interp(1.5, col(A), col(A))",
            ),
            f(
                "integrate",
                "col(A)",
                "Running area by the trapezoid rule, with the row number as x.",
                "integrate(col(A))",
            ),
            f("derivative", "col(A), order", "Mean of the slopes to the neighbouring rows.", "derivative(col(A))"),
            f("sort", "col(A)", "The values in ascending order, missing last.", "sort(col(A))"),
            f("reverse", "col(A)", "The values from the last to the first.", "reverse(col(A))"),
            f("dropNA", "col(A)", "The column without its missing values.", "dropNA(col(A))"),
            f(
                "unique",
                "col(A), sort, occurrence, sort2",
                "Each value once; sort 0 as they come, 2 descending.",
                "unique(col(A))",
            ),
            f("peaks", "col(A), width, height", "Row numbers of the peaks.", "peaks(col(A), 1, 0)"),
            f(
                "treplace",
                "col(A), value, new, condition",
                "Replaces values above value in size by new (condition 12).",
                "treplace(col(A), 2, 0)",
            ),
            f("firstpoint", "col(A)", "First value of the column.", "firstpoint(col(A))"),
            f("lastpoint", "col(A)", "Last value of the column.", "lastpoint(col(A))"),
            f(
                "ismasked",
                "n, col(A)",
                "Whether row n is masked; the number of masked rows for n = 0.",
                "ismasked(0, col(A))",
            ),
        ],
    ),
    (
        "Column operations",
        &[
            f("cumsum", "col(A)", "Running sum down the column.", "cumsum(col(A))"),
            f("diff", "col(A), n", "Difference to the next row; n 1 to 4 pads the ends.", "diff(col(A))"),
            f("shift", "col(A), n", "Column moved down by n rows (up when n is negative).", "shift(col(A), 1)"),
            f("rank", "col(A), order", "Rank, ties share the average; order 1 is descending.", "rank(col(A))"),
            f(
                "lookup",
                "x, xcol, ycol, option, case",
                "Value of ycol at x: option 0 nearest below, 1 above, 2 match.",
                "lookup(1, col(A), col(A))",
            ),
            f("cell", "row, column", "Value at a row and column position of the sheet.", "cell(1, 1)"),
        ],
    ),
    (
        "Date and time",
        &[
            f(
                "date",
                "y, m, d",
                "Date number of y, m, d, or of a date text: date(text, format), MM/dd/yyyy unless said.",
                "date(2020, 1, 1)",
            ),
            f(
                "time",
                "h, m, s",
                "Fraction of a day of h, m, s, or of a time text: time(text, format).",
                "time(12, 0, 0)",
            ),
            f("now", "", "Current date and time.", "now()"),
            f("today", "", "Current date.", "today()"),
            f("year", "d", "Year of a date number.", "year(date(2020, 1, 1))"),
            f("month", "d", "Month of a date number.", "month(date(2020, 1, 1))"),
            f("day", "d", "Day of the month of a date number.", "day(date(2020, 1, 1))"),
            f(
                "weekday",
                "d, n",
                "Day of the week; n 0 Sunday 0 to 6 (default), 1 Sunday 1 to 7, 2 Monday 0 to 6, 3 Monday 1 to 7.",
                "weekday(date(2020, 1, 1), 1)",
            ),
            f(
                "hour",
                "d, elapsed",
                "Hour of the day, 0 to 23; elapsed 1 counts all hours.",
                "hour(date(2020, 1, 1) + 0.75)",
            ),
            f(
                "minute",
                "d, elapsed",
                "Minute of the hour, 0 to 59; elapsed 1 counts all minutes.",
                "minute(time(13, 30, 15))",
            ),
            f(
                "second",
                "d, n, elapsed",
                "Second of the minute; n 1 to the millisecond (default), 0 all digits; elapsed 1 counts all seconds.",
                "second(time(13, 30, 15.5))",
            ),
            f(
                "weeknum",
                "d, start, first",
                "Week of the year; start 1 Sunday, 2 Monday; first 2 wants four days in week 1.",
                "weeknum(date(2020, 1, 11))",
            ),
            f(
                "addday",
                "times",
                "Adds a day each time a column of times of day starts again after 24 hours.",
                "addday(col(A))",
            ),
            f("quarter", "d", "Quarter of the year, 1 to 4.", "quarter(date(2020, 5, 1))"),
            f(
                "datepart",
                "part, d, n",
                "A part of a date: yyyy, q, m, y, d, ww, w, h, n, s, ms, do, to or dyt.",
                "datepart(\"y\", date(2020, 3, 1))",
            ),
            f(
                "datedif",
                "start, end, unit",
                "Difference of two dates in \"Y\", \"M\", \"D\", \"MD\" or \"YM\".",
                "datedif(date(2001, 1, 1), date(2003, 1, 1), \"Y\")",
            ),
            f(
                "monthname",
                "d, n",
                "Name of the month; n 3 three letters (default), 0 full, 1 one letter.",
                "monthname(date(2020, 3, 1), 0)$",
            ),
            f(
                "weekdayname",
                "d, length, numbering",
                "Name of the weekday; length 3 (default), 0 full, 1 one letter, -1 capitals.",
                "weekdayname(date(2020, 3, 1))$",
            ),
            f(
                "yearname",
                "d, n",
                "The year as text; n 0 two digits, 1 with an apostrophe, 2 four digits.",
                "yearname(date(2020, 3, 1), 2)$",
            ),
            f(
                "date2str",
                "d, format",
                "A date written by a format such as \"dd/MM/yyyy HH:mm\".",
                "date2str(date(2020, 3, 1), \"dd MMM yyyy\")$",
            ),
            f("time2str", "d, format", "A time written by a format such as \"HH:mm\".", "time2str(0.1875, \"HH:mm\")$"),
            f(
                "unixtime",
                "t, offset, back",
                "Seconds since 1970 to a date number, at a time zone in hours; back 1 goes the other way.",
                "unixtime(0, 8)",
            ),
        ],
    ),
    (
        "Text",
        &[
            f(
                "text",
                "x, format",
                "Number as text; format \"*3\" gives 3 significant digits, \".2\" 2 decimals.",
                "text(col(A), \"*3\")",
            ),
            f(
                "value",
                "s, decimal",
                "Number written in a text, also 50% or 2k; decimal 1 reads a comma as the decimal point.",
                "value(col(A)$)",
            ),
            f("char", "n", "Character from a Unicode code number (1 to 65535).", "char(181)$"),
            f("code", "s", "Code number of the first character; 0 for empty text.", "code(col(A)$)"),
            f("len", "s", "Number of characters. col(A)$ is the text of a cell.", "len(col(A)$)"),
            f("left", "s, n", "First n characters.", "left(col(A)$, 3)"),
            f("right", "s, n", "Last n characters.", "right(col(A)$, 2)"),
            f("mid", "s, start, n", "n characters from position start (the first is 1).", "mid(col(A)$, 2, 3)"),
            f("upper", "s", "Capital letters.", "upper(col(A)$)"),
            f("lower", "s", "Small letters.", "lower(col(A)$)"),
            f("trim", "s, n", "One space between words and none at the ends; n 1 removes all spaces.", "trim(col(A)$)"),
            f("find", "s, part, start", "Position of part in s, -1 if absent; case matters.", "find(col(A)$, \"1\")"),
            f("search", "s, part, start", "Like find, ignoring case.", "search(col(A)$, \"1\")"),
            f("replace", "s, pos, n, new", "Replaces n characters from pos by new.", "replace(col(A)$, 1, 1, \"x\")"),
            f(
                "substitute",
                "s, new, find, occurrence",
                "Replace matching text; omit occurrence or use 0 for all, 1 for the first, 2 for the second.",
                "substitute(col(A)$, \",\", \".\")$",
            ),
            f(
                "compare",
                "s, t, case",
                "1 when the texts are equal, else 0; case 0 ignores case.",
                "compare(col(A)$, \"1\")",
            ),
            f("exact", "s, t", "1 when the texts are equal with case, else 0.", "exact(col(A)$, \"1\")"),
            f(
                "numextract",
                "s, count, decimal",
                "The count-th number in a text (0 the last); decimal 1 reads a comma as the decimal point.",
                "numextract(col(A)$)",
            ),
            f(
                "numbreak",
                "s, offset, decimal",
                "Position where number and text first change from offset; 0 when they do not.",
                "numbreak(col(A)$)",
            ),
            f(
                "between",
                "s, from, to",
                "The text after from and before the next to.",
                "between(\"a[b]c\", \"[\", \"]\")$",
            ),
            f(
                "comparenocase",
                "s, t",
                "-1, 0 or 1 by the order of the texts, ignoring case.",
                "comparenocase(\"ABC\", \"abc\")",
            ),
            f(
                "findoneof",
                "s, set",
                "Position of the first character of s that is in the set, 0 if none.",
                "findoneof(\"abcdef\", \"xd\")",
            ),
            f("getat", "s, n", "Code number of character n.", "getat(\"abc\", 2)"),
            f(
                "gettoken",
                "s, n, delimiter",
                "Part n of a text split at a delimiter character.",
                "gettoken(\"a|b|c\", 2, \"|\")$",
            ),
            f(
                "matchbegin",
                "s, pattern, start, case",
                "Where a pattern with * and ? starts, -1 if absent; case 1 matches case.",
                "matchbegin(\"search inside\", \"?in\")",
            ),
            f(
                "matchend",
                "s, pattern, start, case",
                "Where a pattern with * and ? ends, -1 if absent.",
                "matchend(\"search inside\", \"in?\")",
            ),
            f(
                "spanincluding",
                "s, set",
                "The characters at the start that are all in the set.",
                "spanincluding(\"cabinet\", \"ac\")$",
            ),
            f(
                "spanexcluding",
                "s, set",
                "The characters before the first one in the set.",
                "spanexcluding(\"Hello World\", \"ho\")$",
            ),
            f(
                "stripleading",
                "s",
                "Without a leading list marker such as \"1.\" or \"a)\".",
                "stripleading(\"1. first\")$",
            ),
            f(
                "numbervalue",
                "s, decimal, group",
                "Number in a text with the given decimal and group separators.",
                "numbervalue(\"5.000,0\", \",\", \".\")",
            ),
            f("isempty", "s", "1 for an empty cell or text, else 0.", "isempty(col(A))"),
            f("istext", "s", "1 for a text or an empty cell, 0 for a number.", "istext(col(A)$)"),
        ],
    ),
    (
        "Random",
        &[
            f("rnd", "", "Uniform random number from 0 up to 1; new in every row.", "rnd()"),
            f("grnd", "", "Normally distributed random number; new in every row.", "grnd()"),
        ],
    ),
];

/// Formulas offered by the Formula menu; `{}` stands for another column of the sheet.
const SAMPLES: &[(&str, &str)] = &[
    ("Scale by a factor", "{}*2"),
    ("Subtract the mean", "{} - mean({})"),
    ("Running sum", "cumsum({})"),
    ("Difference to next row", "diff({})"),
    ("Keep positive values", "ifelse({} > 0, {}, na())"),
    ("Row number", "i"),
    ("Random numbers", "rnd()"),
];

/// Extra formulas of the Formula menu in the multi-column window; `j` is the column position.
const MULTI_SAMPLES: &[(&str, &str)] =
    &[("Scale by column position", "{}*j"), ("Double the column to the left", "wcol(j-1)*2")];

/// The selected columns as the window names them: `B:D` for three or more side by side, else the
/// short names with commas (at most six, then "...").
fn columns_text(selected: &[(usize, String)]) -> String {
    let side_by_side = selected.windows(2).all(|w| w[1].0 == w[0].0 + 1);
    match (selected.first(), selected.last()) {
        (Some(first), Some(last)) if side_by_side && selected.len() > 2 => format!("{}:{}", first.1, last.1),
        _ => {
            let names: Vec<&str> = selected.iter().take(6).map(|s| s.1.as_str()).collect();
            let more = if selected.len() > 6 { ", ..." } else { "" };
            format!("{}{more}", names.join(", "))
        }
    }
}

/// Uses the same catalog and insertion path as the Function menu.
#[derive(Default)]
struct FunctionSearch {
    query: String,
    selected: Option<(usize, usize)>,
    focus: bool,
}

impl FunctionSearch {
    fn matches(&self) -> Vec<(usize, usize)> {
        let query = self.query.to_lowercase();
        let terms: Vec<&str> = query.split_whitespace().collect();
        FUNCTIONS
            .iter()
            .enumerate()
            .flat_map(|(g, (group, functions))| {
                let terms = &terms;
                functions.iter().enumerate().filter_map(move |(k, f)| {
                    let searchable = format!("{group} {} {} {}", f.name, f.args, f.about).to_lowercase();
                    terms.iter().all(|term| searchable.contains(term)).then_some((g, k))
                })
            })
            .collect()
    }

    /// Returns the chosen catalog entry and whether the search window remains open.
    fn show(&mut self, ctx: &egui::Context) -> (Option<(usize, usize)>, bool) {
        let mut open = true;
        let mut close = false;
        let mut picked = None;
        egui::Window::new("Search and Insert Functions")
            .id(egui::Id::new("set_values_function_search"))
            .order(egui::Order::Foreground)
            .open(&mut open)
            .collapsible(false)
            .default_width(500.0)
            .show(ctx, |ui| {
                let label = ui.label("Search functions");
                let search = ui
                    .add(
                        egui::TextEdit::singleline(&mut self.query)
                            .id(egui::Id::new("set_values_function_query"))
                            .desired_width(f32::INFINITY)
                            .hint_text("Name, category or description"),
                    )
                    .labelled_by(label.id);
                if self.focus {
                    search.request_focus();
                    self.focus = false;
                }
                let matches = self.matches();
                if !self.selected.is_some_and(|p| matches.contains(&p)) {
                    self.selected = matches.first().copied();
                }
                egui::ScrollArea::vertical().max_height(190.0).show(ui, |ui| {
                    if matches.is_empty() {
                        ui.label("No matching functions");
                    }
                    for &(g, k) in &matches {
                        let function = &FUNCTIONS[g].1[k];
                        let row = ui.selectable_label(
                            self.selected == Some((g, k)),
                            format!("{}({})", function.name, function.args),
                        );
                        if row.clicked() {
                            self.selected = Some((g, k));
                        }
                        if row.double_clicked() {
                            picked = Some((g, k));
                        }
                    }
                });
                ui.separator();
                if let Some((g, k)) = self.selected {
                    let function = &FUNCTIONS[g].1[k];
                    ui.label(function.about);
                    ui.monospace(format!("Example: {}", function.example));
                }
                ui.horizontal(|ui| {
                    if ui.add_enabled(self.selected.is_some(), push(egui::Button::new("Add Function"))).clicked() {
                        picked = self.selected;
                    }
                    if ui.push_button("Cancel Search").clicked() {
                        close = true;
                    }
                });
                if search.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    picked = self.selected;
                }
                close |= ui.input(|i| i.key_pressed(egui::Key::Escape));
            });
        (picked, open && !close && picked.is_none())
    }
}

/// What the dialog edits; two snapshots are compared to decide whether Apply is enabled.
#[derive(Clone, PartialEq)]
struct Fields {
    formula: String,
    /// Row range as typed; empty means automatic (the first or last row of the sheet).
    from: String,
    to: String,
    mode: RecalcMode,
    /// Multi-column window: the columns as sheet positions `j` (1-based), as typed; empty in the
    /// single-column window. Origin's "Col (j): From .. To" row (expression-language 7.1).
    j_from: String,
    j_to: String,
}

pub struct SetValuesDialog {
    /// The column shown (the first of `columns` in the sheet in the multi-column window).
    column: ColumnId,
    /// The selected columns in sheet order; empty in the single-column window.
    columns: Vec<ColumnId>,
    fields: Fields,
    /// The values as last applied (or as opened); Apply is enabled when `fields` differs.
    saved: Fields,
    problem: Option<String>,
    focus: bool,
    /// The function whose description is shown below the formula box.
    described: Option<(usize, usize)>,
    search: Option<FunctionSearch>,
    show_scripts: bool,
    scripts: String,
    /// Whether the Before Formula Scripts box was edited last (T423): a picked reference then goes there.
    in_scripts: bool,
}

impl SetValuesDialog {
    pub fn new(project: &Project, column: ColumnId) -> Option<Self> {
        let fields = Self::read(project, column)?;
        Some(SetValuesDialog {
            column,
            columns: Vec::new(),
            saved: fields.clone(),
            fields,
            problem: None,
            focus: true,
            described: None,
            search: None,
            show_scripts: true,
            // T307: the column's Before Formula Scripts.
            scripts: project.column(column).and_then(|c| c.before_formula.clone()).unwrap_or_default(),
            in_scripts: false,
        })
    }

    /// The Set Multiple Columns Values window. `None` unless two or more different columns of one
    /// sheet are given. The fields start from what the columns share: the same formula, rows and
    /// recalculation on all of them, otherwise empty and Manual.
    pub fn new_multiple(project: &Project, columns: &[ColumnId]) -> Option<Self> {
        let (_, sheet, _) = project.locate(*columns.first()?)?;
        let columns_in_sheet: Vec<ColumnId> =
            sheet.columns.iter().map(|c| c.id).filter(|id| columns.contains(id)).collect();
        // Every given column must be on this sheet.
        if columns_in_sheet.len() < 2 || columns.iter().any(|c| !columns_in_sheet.contains(c)) {
            return None;
        }
        let columns = columns_in_sheet;
        let reads: Vec<Fields> = columns.iter().map(|&c| Self::read(project, c)).collect::<Option<_>>()?;
        let fields = if reads.iter().all(|r| *r == reads[0]) {
            reads[0].clone()
        } else {
            Fields {
                formula: String::new(),
                from: String::new(),
                to: String::new(),
                mode: RecalcMode::Manual,
                j_from: String::new(),
                j_to: String::new(),
            }
        };
        let positions: Vec<usize> =
            sheet.columns.iter().enumerate().filter(|(_, c)| columns.contains(&c.id)).map(|(k, _)| k + 1).collect();
        let fields = Fields { j_from: positions.first()?.to_string(), j_to: positions.last()?.to_string(), ..fields };
        let mut d = Self::new(project, columns[0])?;
        d.columns = columns;
        d.saved = fields.clone();
        d.fields = fields;
        Some(d)
    }

    fn is_multiple(&self) -> bool {
        !self.columns.is_empty()
    }

    fn read(project: &Project, column: ColumnId) -> Option<Fields> {
        let (_, _, c) = project.locate(column)?;
        let (from, to) = match &c.formula_rows {
            Some(r) => ((r.start + 1).to_string(), r.end.to_string()),
            None => (String::new(), String::new()),
        };
        Some(Fields {
            formula: c.formula.clone().unwrap_or_default(),
            from,
            to,
            // Origin opens the dialog on Manual for a column that has no recalculating formula.
            mode: if c.is_locked() { c.recalc } else { RecalcMode::Manual },
            j_from: String::new(),
            j_to: String::new(),
        })
    }

    /// The columns the multi-column window sets: the selection while the "Col (j)" range still
    /// spans it as opened, otherwise every column of the sheet at positions From to To (1-based,
    /// as Origin's range of `j`). `ids` are the columns of the sheet in order.
    fn targets(&self, ids: &[ColumnId]) -> Result<Vec<ColumnId>, String> {
        if self.fields.j_from == self.saved.j_from && self.fields.j_to == self.saved.j_to {
            return Ok(self.columns.clone());
        }
        let n = ids.len();
        let parse = |t: &str| t.trim().parse::<usize>().ok().filter(|&j| (1..=n).contains(&j));
        match (parse(&self.fields.j_from), parse(&self.fields.j_to)) {
            (Some(a), Some(b)) if a <= b => Ok(ids[a - 1..b].to_vec()),
            _ => Err(format!("Col (j) needs whole numbers from 1 to {n}, From not above To")),
        }
    }

    /// Switches to another column of the sheet (the arrow buttons next to `Col(X)=`).
    fn go_to(&mut self, project: &Project, column: ColumnId) {
        if let Some(fields) = Self::read(project, column) {
            self.column = column;
            self.saved = fields.clone();
            self.fields = fields;
            self.problem = None;
            self.focus = true;
            self.search = None;
            self.in_scripts = false;
        }
    }

    /// Types a formula (tests).
    #[cfg(test)]
    pub fn set_formula(&mut self, formula: &str) {
        self.fields.formula = formula.to_string();
    }

    /// The Before Formula Scripts as typed (tests).
    #[cfg(test)]
    pub fn scripts(&self) -> &str {
        &self.scripts
    }

    /// The formula as typed (tests).
    #[cfg(test)]
    pub fn formula(&self) -> &str {
        &self.fields.formula
    }

    /// Types a row range (tests).
    #[cfg(test)]
    pub fn set_rows(&mut self, from: &str, to: &str) {
        self.fields.from = from.to_string();
        self.fields.to = to.to_string();
    }

    fn is_dirty(&self) -> bool {
        self.fields != self.saved
    }

    /// The row range as the model takes it (0-based, end exclusive); `None` when both ends are
    /// automatic. A blank end is the first or last row of the sheet.
    fn rows(&self, row_count: usize) -> Result<Option<std::ops::Range<usize>>, String> {
        let (from, to) = (self.fields.from.trim(), self.fields.to.trim());
        if from.is_empty() && to.is_empty() {
            return Ok(None);
        }
        let number = |s: &str, default: usize| -> Result<usize, String> {
            if s.is_empty() {
                return Ok(default);
            }
            match s.parse::<usize>() {
                Ok(n) if n >= 1 => Ok(n.min(argos_core::formula::MAX_FORMULA_ROWS)),
                _ => Err(format!("\"{s}\" is not a row number")),
            }
        };
        let (a, b) = (number(from, 1)?, number(to, row_count.max(1))?);
        Ok(Some((a - 1)..b.max(a)))
    }

    /// The column the window sets (the first of several).
    pub fn target(&self) -> ColumnId {
        self.column
    }

    /// Puts a column, cell or range reference picked in a sheet into the formula at the cursor (T423).
    pub fn insert_reference(&mut self, ctx: &egui::Context, text: &str) {
        self.insert(ctx, text);
    }

    /// Puts text into the box edited last (T423): the Before Formula Scripts box when it was, else the formula,
    /// at its cursor.
    fn insert(&mut self, ctx: &egui::Context, text: &str) {
        let (id, field) = if self.in_scripts && self.show_scripts {
            (egui::Id::new("set_values_scripts"), &mut self.scripts)
        } else {
            (egui::Id::new("set_values_formula"), &mut self.fields.formula)
        };
        let mut state = egui::TextEdit::load_state(ctx, id).unwrap_or_default();
        let chars = field.chars().count();
        let at = state.cursor.char_range().map_or(chars, |r| r.primary.index.min(chars));
        let byte = field.char_indices().nth(at).map_or(field.len(), |(b, _)| b);
        field.insert_str(byte, text);
        let end = egui::text::CCursor::new(at + text.chars().count());
        state.cursor.set_char_range(Some(egui::text::CCursorRange::one(end)));
        state.store(ctx, id);
        ctx.memory_mut(|m| m.request_focus(id));
    }

    /// Draws the window. Returns `false` when it was closed.
    pub fn show(&mut self, ctx: &egui::Context, doc: &mut Document) -> bool {
        let Some((book, sheet, column)) = doc.project().locate(self.column) else {
            return false;
        };
        let target = column.short_name.clone();
        let multiple = self.is_multiple();
        // Short names of the selected columns, and whether they sit side by side in the sheet.
        let selected: Vec<(usize, String)> = sheet
            .columns
            .iter()
            .enumerate()
            .filter(|(_, c)| self.columns.contains(&c.id))
            .map(|(k, c)| (k, c.short_name.clone()))
            .collect();
        let title = if multiple {
            // Origin's title (expression-language 7.1); egui needs a unique one per sheet.
            format!("Set Values - Multiple Columns - [{}]{}", book.name, sheet.name)
        } else {
            format!(
                "Set Values - [{}]{}!Col(\"{}\")",
                book.name,
                sheet.name,
                if column.long_name.is_empty() { &target } else { &column.long_name }
            )
        };
        let row_count = sheet.row_count();
        let position = sheet.columns.iter().position(|c| c.id == self.column).unwrap_or(0);
        let ids: Vec<ColumnId> = sheet.columns.iter().map(|c| c.id).collect();
        let others: Vec<(String, String)> = sheet
            .columns
            .iter()
            .map(|c| (c.short_name.clone(), if c.units.is_empty() { c.long_name.clone() } else { c.axis_title() }))
            .collect();
        let is_target = |short: &str| if multiple { selected.iter().any(|s| s.1 == short) } else { short == target };
        let sample_column =
            others.iter().map(|o| o.0.clone()).find(|s| !is_target(s)).unwrap_or_else(|| target.clone());

        let mut open = true;
        let mut close = false;
        let mut apply = false;
        let mut goto = None;
        let mut inserted: Option<String> = None;
        let mut replace: Option<String> = None;
        let mut hover: Option<(usize, usize)> = None;
        let mut picked: Option<(usize, usize)> = None;
        egui::Window::new(title)
            .id(egui::Id::new("set_values"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .enabled(self.search.is_none())
            .show(ctx, |ui| {
                ui.set_width(405.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    ui.menu_button("Formula", |ui| {
                        let multi: &[(&str, &str)] = if multiple { MULTI_SAMPLES } else { &[] };
                        for (label, sample) in multi.iter().chain(SAMPLES) {
                            if ui.push_button(*label).clicked() {
                                replace = Some(sample.replace("{}", &format!("col({sample_column})")));
                                ui.close();
                            }
                        }
                    });
                    ui.menu_button("wcol(1)", |ui| {
                        if multiple {
                            for text in ["wcol(j-1)", "wcol(j+1)"] {
                                if ui.push_button(text).clicked() {
                                    inserted = Some(text.to_string());
                                    ui.close();
                                }
                            }
                            ui.separator();
                        }
                        for n in 1..=ids.len() {
                            if ui.push_button(format!("wcol({n})")).clicked() {
                                inserted = Some(format!("wcol({n})"));
                                ui.close();
                            }
                        }
                    });
                    ui.menu_button("Col(A)", |ui| {
                        for (short, label) in &others {
                            let button = ui.push_button(format!("Col({short})"));
                            let button = if label.is_empty() { button } else { button.on_hover_text(label) };
                            if button.clicked() {
                                inserted = Some(format!("col({short})"));
                                ui.close();
                            }
                        }
                    });
                    ui.menu_button("Function", |ui| {
                        if ui.push_button("Search Functions...").clicked() {
                            self.search = Some(FunctionSearch { focus: true, ..Default::default() });
                            ui.close();
                        }
                        ui.separator();
                        for (g, (group, funcs)) in FUNCTIONS.iter().enumerate() {
                            ui.menu_button(*group, |ui| {
                                // The longest group is taller than a small window.
                                egui::ScrollArea::vertical().max_height(440.0).show(ui, |ui| {
                                    for (k, func) in funcs.iter().enumerate() {
                                        let r = ui.push_button(func.name);
                                        if r.hovered() {
                                            hover = Some((g, k));
                                        }
                                        if r.clicked() {
                                            picked = Some((g, k));
                                            ui.close();
                                        }
                                    }
                                });
                            });
                        }
                    });
                    ui.menu_button("Variables", |ui| {
                        let mut variables = vec![("i", "The row number, counted from 1")];
                        if multiple {
                            variables.push(("j", "The column position in the sheet, counted from 1"));
                        }
                        variables.extend([("pi", "3.14159..."), ("e", "2.71828...")]);
                        for (text, hint) in variables {
                            if ui.push_button(text).on_hover_text(hint).clicked() {
                                inserted = Some(text.to_string());
                                ui.close();
                            }
                        }
                    });
                    ui.menu_button("Options", |ui| {
                        ui.checkbox(&mut self.show_scripts, "Before Formula Scripts");
                    });
                });
                ui.add_space(2.0);
                ui.horizontal(|ui| {
                    ui.label("Row (i):  From");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.fields.from)
                            .desired_width(60.0)
                            .hint_text("<auto>")
                            .id(egui::Id::new("set_values_from")),
                    );
                    ui.label("To");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.fields.to)
                            .desired_width(60.0)
                            .hint_text("<auto>")
                            .id(egui::Id::new("set_values_to")),
                    );
                });
                if multiple {
                    // Origin's second row: the columns as sheet positions j, editable.
                    ui.horizontal(|ui| {
                        ui.label("Col (j):  From");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.fields.j_from)
                                .desired_width(60.0)
                                .id(egui::Id::new("set_values_j_from")),
                        );
                        ui.label("To");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.fields.j_to)
                                .desired_width(60.0)
                                .id(egui::Id::new("set_values_j_to")),
                        );
                    });
                }
                ui.horizontal(|ui| {
                    let label = if multiple { "wcol(j) =".to_string() } else { format!("Col({target})=") };
                    let shown = ui.label(RichText::new(label).strong());
                    if multiple {
                        shown.on_hover_text(format!("Sets the columns {}", columns_text(&selected)));
                    }
                    ui.add_space(8.0);
                    if ui.push_button("Find...").on_hover_text("Search and insert a function").clicked() {
                        self.search = Some(FunctionSearch { focus: true, ..Default::default() });
                    }
                    // First, previous, next, last column of the sheet. The window of several columns
                    // edits them together: the buttons are there but greyed, as in Origin.
                    let navigation: &[(&str, &str, Option<usize>)] = &[
                        ("|<", "First column", Some(0)),
                        ("<", "Previous column", position.checked_sub(1)),
                        (">", "Next column", (position + 1 < ids.len()).then_some(position + 1)),
                        (">|", "Last column", Some(ids.len().saturating_sub(1))),
                    ];
                    for &(text, hint, to) in navigation {
                        let on = !multiple && to.is_some_and(|t| t != position);
                        let b = ui.add_enabled(on, push(egui::Button::new(text).small()));
                        if b.on_hover_text(hint).clicked() {
                            goto = to.map(|t| ids[t]);
                        }
                    }
                });
                let edit = ui.add(
                    egui::TextEdit::multiline(&mut self.fields.formula)
                        .id(egui::Id::new("set_values_formula"))
                        .font(egui::TextStyle::Monospace)
                        .desired_rows(5)
                        .desired_width(f32::INFINITY)
                        .hint_text("Enter a one-line expression, or pick a sample from the Formula menu"),
                );
                if edit.has_focus() {
                    self.in_scripts = false;
                }
                if self.focus {
                    edit.request_focus();
                    self.focus = false;
                }
                let shown = hover.or(self.described);
                match shown.and_then(|(g, k)| FUNCTIONS.get(g).and_then(|g| g.1.get(k))) {
                    Some(func) => {
                        ui.label(
                            RichText::new(format!(
                                "{}({}): {}  Example: {}",
                                func.name, func.args, func.about, func.example
                            ))
                            .small(),
                        );
                    }
                    None => {
                        ui.label(
                            RichText::new("Pick a function from the Function menu to see what it does.").small().weak(),
                        );
                    }
                }
                if let Some(p) = &self.problem {
                    ui.colored_label(egui::Color32::from_rgb(170, 30, 30), p);
                }
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.label("Recalculate");
                    egui::ComboBox::from_id_salt("set_values_recalc")
                        .selected_text(self.fields.mode.label())
                        .width(80.0)
                        .show_ui(ui, |ui| {
                            for m in RecalcMode::ALL {
                                let hint = match m {
                                    RecalcMode::None => "Run the formula once; the values are plain data afterwards",
                                    RecalcMode::Auto => "Recalculate whenever a column the formula reads changes",
                                    RecalcMode::Manual => "Mark the column when an input changes; recalculate by hand",
                                };
                                ui.selectable_value(&mut self.fields.mode, m, m.label()).on_hover_text(hint);
                            }
                        });
                    ui.add_space(8.0);
                    if ui.push_button("OK").clicked() {
                        if self.is_dirty() || !self.fields.formula.trim().is_empty() {
                            apply = true;
                        }
                        close = true;
                    }
                    if ui.push_button("Cancel").clicked() {
                        close = true;
                    }
                    if ui.add_enabled(self.is_dirty(), push(egui::Button::new("Apply"))).clicked() {
                        apply = true;
                    }
                });
                ui.add_space(2.0);
                ui.horizontal(|ui| {
                    let arrow = if self.show_scripts { "v" } else { ">" };
                    if ui.small_push_button(arrow).on_hover_text("Show or hide the script box").clicked() {
                        self.show_scripts = !self.show_scripts;
                    }
                    ui.label("Before Formula Scripts");
                });
                if !self.show_scripts {
                    self.in_scripts = false;
                }
                if self.show_scripts {
                    // T307: statements `name = expression` (one per line or separated by `;`) whose names
                    // the formula can use, as Origin's LabTalk variables there.
                    let response = ui.add(
                        egui::TextEdit::multiline(&mut self.scripts)
                            .id(egui::Id::new("set_values_scripts"))
                            .desired_rows(3)
                            .desired_width(f32::INFINITY)
                            .hint_text("e.g.  double m = mean(col(B));  gamfit(col(A), a, b);   then use m, a, b in the formula"),
                    );
                    // Kept apart from the formula box: a reference picked in the sheet goes to the box edited last (T423).
                    if response.has_focus() {
                        self.in_scripts = true;
                    }
                    response.widget_info(|| {
                        egui::WidgetInfo::labeled(egui::WidgetType::TextEdit, true, "Before Formula Scripts box")
                    });
                }
            });

        if !open || close {
            self.search = None;
        } else if let Some(search) = &mut self.search {
            let (chosen, keep_open) = search.show(ctx);
            if let Some(chosen) = chosen {
                picked = Some(chosen);
            }
            if !keep_open {
                self.search = None;
                // The box edited last gets the focus back (T423). A picked function is inserted there below, which
                // requests the focus itself; the formula box must not take it on the next frame.
                if self.in_scripts && self.show_scripts {
                    ctx.memory_mut(|m| m.request_focus(egui::Id::new("set_values_scripts")));
                } else if picked.is_none() {
                    self.focus = true;
                }
            }
        }

        if let Some(p) = picked {
            self.described = Some(p);
            if let Some(func) = FUNCTIONS.get(p.0).and_then(|g| g.1.get(p.1)) {
                inserted = Some(format!("{}()", func.name));
            }
        }
        if let Some(text) = replace {
            self.fields.formula = text;
        }
        if let Some(text) = inserted {
            self.insert(ctx, &text);
        }
        if let Some(c) = goto {
            self.go_to(doc.project(), c);
            return open;
        }

        if apply {
            match self.rows(row_count) {
                Err(e) => {
                    self.problem = Some(e);
                    close = false;
                }
                Ok(rows) => {
                    let (id, formula, mode) = (self.column, self.fields.formula.clone(), self.fields.mode);
                    let script = self.scripts.clone();
                    let targets = if multiple { self.targets(&ids) } else { Ok(Vec::new()) };
                    let result = if multiple {
                        match targets {
                            Ok(targets) => {
                                let r = doc.edit("Set multiple columns values", |p| {
                                    p.set_columns_values_scripted(&targets, &script, &formula, rows, mode)
                                });
                                if r.is_ok() {
                                    self.column = targets[0];
                                    self.columns = targets;
                                }
                                r.map_err(|e| e.to_string())
                            }
                            Err(e) => Err(e),
                        }
                    } else {
                        doc.edit("Set column values", move |p| {
                            p.set_column_values_scripted(id, &script, &formula, rows, mode)
                        })
                        .map_err(|e| e.to_string())
                    };
                    match result {
                        Ok(()) => {
                            self.problem = None;
                            // Reread: a formula that reads its own column runs once, as "None".
                            let modes: Vec<RecalcMode> =
                                if multiple { self.columns.clone() } else { vec![self.column] }
                                    .iter()
                                    .filter_map(|&c| Self::read(doc.project(), c).map(|f| f.mode))
                                    .collect();
                            if let Some(&first) = modes.first()
                                && modes.iter().all(|m| *m == first)
                            {
                                self.fields.mode = first;
                            }
                            self.saved = self.fields.clone();
                        }
                        Err(e) => {
                            self.problem = Some(e.to_string());
                            close = false;
                        }
                    }
                }
            }
        }
        open && !close
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use argos_expr::{Expr, SimpleHost};
    use egui_kittest::Harness;
    use egui_kittest::kittest::{NodeT, Queryable};

    struct SearchState {
        doc: Document,
        dialog: Option<SetValuesDialog>,
        target: ColumnId,
    }

    fn search_harness() -> Harness<'static, SearchState> {
        let mut project = Project::new();
        let book = project.add_workbook("");
        project
            .add_column(book, 0, argos_core::Designation::X, argos_core::ColumnData::numeric(vec![1.0, 4.0, 9.0]))
            .unwrap();
        let target =
            project.add_column(book, 0, argos_core::Designation::Y, argos_core::ColumnData::default()).unwrap();
        let dialog = SetValuesDialog::new(&project, target);
        let mut harness = Harness::builder().with_size(egui::vec2(1050.0, 800.0)).with_step_dt(0.02).build_state(
            |ctx, state: &mut SearchState| {
                if let Some(dialog) = &mut state.dialog
                    && !dialog.show(ctx, &mut state.doc)
                {
                    state.dialog = None;
                }
            },
            SearchState { doc: Document::new(project), dialog, target },
        );
        harness.run_steps(6);
        harness
    }

    fn open_search(h: &mut Harness<'static, SearchState>, query: &str) {
        h.get_by_label("Find...").click();
        h.run_steps(6);
        h.get_by_label("Search functions").type_text(query);
        h.run_steps(6);
    }

    #[test]
    fn function_search_filters_names_descriptions_and_categories_without_copying_the_catalog() {
        for (query, name) in
            [("SQRt", "sqrt"), ("square root", "sqrt"), ("population", "stddevp"), ("date year", "year")]
        {
            let search = FunctionSearch { query: query.into(), ..Default::default() };
            assert!(search.matches().iter().any(|&(g, k)| FUNCTIONS[g].1[k].name == name), "{query}");
        }
        assert!(FunctionSearch { query: "no_such_function".into(), ..Default::default() }.matches().is_empty());
    }

    #[test]
    fn a_choice_function_picked_from_the_search_fills_a_text_and_numeric_column() {
        let mut h = search_harness();
        open_search(&mut h, "condition that is true");
        assert!(h.query_by_label("ifs(c1, v1, c2, v2, ...)").is_some());
        h.get_by_label("Add Function").click();
        h.run_steps(6);
        assert_eq!(h.state().dialog.as_ref().unwrap().fields.formula, "ifs()");
        h.key_press(egui::Key::ArrowLeft);
        h.run_steps(2);
        h.event(egui::Event::Text("col(A)>5, \"big\", col(A)>2, col(A), 1, weekdayname(date(3/5/2014))".into()));
        h.run_steps(6);
        h.get_by_label("Apply").click();
        h.run_steps(6);
        let target = h.state().target;
        let data = &h.state().doc.project().column(target).unwrap().data;
        assert_eq!(data.text_cell(0), Some("Wed"));
        assert_eq!(data.text_cell(2), Some("big"));
        assert_eq!(h.state().doc.project().numeric(target).map(|v| v[1]), Some(4.0));
    }

    #[test]
    fn function_search_inserts_a_choice_and_apply_is_one_undo_step() {
        let mut h = search_harness();
        open_search(&mut h, "square root");
        assert!(h.query_by_label("sqrt(x)").is_some());
        h.get_by_label("Add Function").click();
        h.run_steps(6);
        assert!(h.state().dialog.as_ref().unwrap().search.is_none());
        assert_eq!(h.state().dialog.as_ref().unwrap().fields.formula, "sqrt()");
        assert!(!h.state().doc.dirty, "choosing a function only edits the formula");
        h.key_press(egui::Key::ArrowLeft);
        h.run_steps(2);
        h.event(egui::Event::Text("col(A)".into()));
        h.run_steps(6);
        assert_eq!(h.state().dialog.as_ref().unwrap().fields.formula, "sqrt(col(A))");
        h.get_by_label("Apply").click();
        h.run_steps(6);
        let target = h.state().target;
        assert_eq!(h.state().doc.project().numeric(target).unwrap(), [1.0, 2.0, 3.0]);
        h.state_mut().doc.undo();
        assert!(h.state().doc.project().numeric(target).unwrap().is_empty());
        h.state_mut().doc.redo();
        assert_eq!(h.state().doc.project().numeric(target).unwrap(), [1.0, 2.0, 3.0]);
    }

    #[test]
    fn cancel_search_and_no_results_leave_formula_and_data_unchanged() {
        let mut h = search_harness();
        open_search(&mut h, "no_such_function");
        assert!(h.query_by_label("No matching functions").is_some());
        assert!(h.state().dialog.as_ref().unwrap().search.as_ref().unwrap().selected.is_none());
        assert!(h.get_by_label("Add Function").accesskit_node().is_disabled());
        h.get_by_label("Cancel Search").click();
        h.run_steps(6);
        assert!(h.state().dialog.as_ref().unwrap().search.is_none());
        assert_eq!(h.state().dialog.as_ref().unwrap().fields.formula, "");
        assert!(!h.state().dialog.as_ref().unwrap().is_dirty());
        assert!(!h.state().doc.dirty);
    }

    #[test]
    fn escape_closes_only_search_and_enter_inserts_the_selected_function() {
        let mut h = search_harness();
        open_search(&mut h, "square root");
        h.key_press(egui::Key::Escape);
        h.run_steps(6);
        assert!(h.state().dialog.as_ref().unwrap().search.is_none());
        assert_eq!(h.state().dialog.as_ref().unwrap().fields.formula, "");
        open_search(&mut h, "square root");
        h.key_press(egui::Key::Enter);
        h.run_steps(6);
        assert!(h.state().dialog.as_ref().unwrap().search.is_none());
        assert_eq!(h.state().dialog.as_ref().unwrap().fields.formula, "sqrt()");
        assert!(!h.state().doc.dirty);
    }

    #[test]
    fn searching_preserves_the_formula_cursor_with_unicode_text() {
        let mut h = search_harness();
        h.state_mut().dialog.as_mut().unwrap().set_formula("\"µ\" + 1");
        h.run_steps(6);
        let ctx = h.ctx.clone();
        let id = egui::Id::new("set_values_formula");
        let mut state = egui::TextEdit::load_state(&ctx, id).unwrap();
        state.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(6))));
        state.store(&ctx, id);
        open_search(&mut h, "square root");
        h.get_by_label("Add Function").click();
        h.run_steps(6);
        assert_eq!(h.state().dialog.as_ref().unwrap().fields.formula, "\"µ\" + sqrt()1");
        assert!(!h.state().doc.dirty);
    }

    #[test]
    fn double_clicking_a_search_result_inserts_it_once() {
        let mut h = search_harness();
        open_search(&mut h, "square root");
        // Egui counts consecutive clicks across widgets. Let the search-field click expire.
        h.run_steps(20);
        h.get_by_label("sqrt(x)").click();
        h.run_steps(2);
        assert!(h.state().dialog.as_ref().unwrap().search.is_some(), "a single click only selects");
        h.get_by_label("sqrt(x)").click();
        h.run_steps(6);
        assert!(h.state().dialog.as_ref().unwrap().search.is_none());
        assert_eq!(h.state().dialog.as_ref().unwrap().fields.formula, "sqrt()");
        assert!(!h.state().doc.dirty);
    }

    /// T785: from the Function menu (in the group Conversion, new, and at the end of the longest group) and by search.
    #[test]
    fn the_new_maths_functions_are_inserted_and_applied() {
        let mut h = search_harness();
        let formula = |h: &Harness<'static, SearchState>| h.state().dialog.as_ref().unwrap().fields.formula.clone();
        let values =
            |h: &Harness<'static, SearchState>| h.state().doc.project().numeric(h.state().target).unwrap().to_vec();
        let from_menu = |h: &mut Harness<'static, SearchState>, group: &str, name: &str| {
            for label in ["Function", &format!("{group} ⏵"), name] {
                h.get_by_label(label).click();
                h.run_steps(8);
            }
        };
        let type_text = |h: &mut Harness<'static, SearchState>, text: &str| {
            h.event(egui::Event::Text(text.into()));
            h.run_steps(4);
        };
        from_menu(&mut h, "Conversion", "convert");
        assert_eq!(formula(&h), "convert()");
        h.key_press(egui::Key::ArrowLeft);
        h.run_steps(2);
        type_text(&mut h, "col(A), \"C\", \"F\"");
        h.get_by_label("Apply").click();
        h.run_steps(6);
        assert_eq!(values(&h), [33.8, 39.2, 48.2]);

        h.state_mut().dialog.as_mut().unwrap().set_formula("");
        h.run_steps(6);
        open_search(&mut h, "mod2");
        assert!(h.query_by_label("mod2(n, m)").is_some());
        h.get_by_label("Add Function").click();
        h.run_steps(6);
        assert_eq!(formula(&h), "mod2()");
        h.key_press(egui::Key::ArrowLeft);
        h.run_steps(2);
        type_text(&mut h, "-col(A), 3");
        h.get_by_label("Apply").click();
        h.run_steps(6);
        assert_eq!(values(&h), [2.0, 2.0, 0.0]);
    }

    /// T786: from the new groups of the Function menu, from the end of the longest one, and by search.
    #[test]
    fn distribution_and_special_functions_are_inserted_and_applied() {
        let mut h = search_harness();
        let formula = |h: &Harness<'static, SearchState>| h.state().dialog.as_ref().unwrap().fields.formula.clone();
        let apply = |h: &mut Harness<'static, SearchState>, inserted: &str, arguments: &str, want: [f64; 3]| {
            assert_eq!(formula(h), inserted);
            h.key_press(egui::Key::ArrowLeft);
            h.run_steps(2);
            h.event(egui::Event::Text(arguments.into()));
            h.run_steps(4);
            h.get_by_label("Apply").click();
            h.run_steps(6);
            let values = h.state().doc.project().numeric(h.state().target).unwrap().to_vec();
            for (got, want) in values.iter().zip(want) {
                assert!((got - want).abs() < 1e-14, "{inserted} {arguments}: {values:?}");
            }
            h.state_mut().dialog.as_mut().unwrap().set_formula("");
            h.run_steps(6);
        };
        let up = |x: f64| (-0.5 * x).exp();
        for (group, name, arguments, want) in [
            ("Cumulative distribution", "chi2cdf", "col(A), 2, 1", [up(1.0), up(4.0), up(9.0)]),
            ("Probability density", "normpdf", "0, 0, col(A)", [1.0, 4.0, 9.0].map(|s| 0.398_942_280_401_432_7 / s)),
            ("Inverse distribution", "expinv", "1 - exp(-1), col(A)", [1.0, 0.25, 1.0 / 9.0]),
            ("Special", "lambertW", "col(A) * exp(col(A))", [1.0, 4.0, 9.0]),
        ] {
            for label in ["Function", &format!("{group} ⏵")] {
                h.get_by_label(label).click();
                h.run_steps(8);
            }
            // A long group scrolls.
            h.get_by_label(name).scroll_to_me();
            h.run_steps(8);
            h.get_by_label(name).click();
            h.run_steps(8);
            apply(&mut h, &format!("{name}()"), arguments, want);
        }

        open_search(&mut h, "inverse standard normal");
        assert!(h.query_by_label("norminv(p)").is_some());
        assert!(h.query_by_label("normcdf(x, tail)").is_none());
        h.get_by_label("Add Function").click();
        h.run_steps(6);
        apply(&mut h, "norminv()", "0.5 + 0 * i", [0.0; 3]);
    }

    /// The menu would show a name twice, and the search too.
    #[test]
    fn no_function_is_listed_twice() {
        let mut names: Vec<_> = FUNCTIONS.iter().flat_map(|(_, f)| f.iter().map(|f| f.name)).collect();
        let count = names.len();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), count);
    }

    #[test]
    fn every_listed_function_evaluates_in_the_expression_engine() {
        let a = [1.0, 2.0, 3.0];
        let host = SimpleHost::new().short("A", &a).at_row(1);
        for (_, funcs) in FUNCTIONS {
            for func in *funcs {
                let e = Expr::parse(func.example).unwrap_or_else(|e| panic!("{}: {e}", func.example));
                e.eval_rows(&host, 3).unwrap_or_else(|e| panic!("{}: {e}", func.example));
                assert!(func.example.starts_with(func.name), "{}", func.name);
            }
        }
    }

    #[test]
    fn the_samples_parse() {
        for (_, s) in SAMPLES {
            Expr::parse(&s.replace("{}", "col(A)")).unwrap();
        }
    }
}
