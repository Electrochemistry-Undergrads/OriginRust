//! The maths functions of T785: the numbers that OriginLab's function reference prints (docs.originlab.com/labtalk/ref,
//! one page per function), and the edges.

use argos_expr::{Expr, SimpleHost, Value, round_decimals};

fn ev(src: &str) -> f64 {
    let e = Expr::parse(src).unwrap_or_else(|e| panic!("{src}: {e}"));
    e.eval(&SimpleHost::new()).unwrap_or_else(|e| panic!("{src}: {e}"))
}

fn text(src: &str) -> String {
    match &Expr::parse(src).unwrap().eval_values(&SimpleHost::new(), 1).unwrap()[0] {
        Value::Text(s) => s.clone(),
        v => panic!("{src} gave {v:?}"),
    }
}

/// `want` as printed, so to half a unit of its last digit.
fn printed(src: &str, want: &str) {
    let got = ev(src);
    let decimals = want.split(['E', 'e']).next().unwrap().split_once('.').map_or(0, |(_, d)| d.len() as i32);
    let exp: i32 = want.split_once(['E', 'e']).map_or(0, |(_, e)| e.parse().unwrap());
    let unit = 10f64.powi(exp - decimals);
    let value: f64 = want.parse().unwrap();
    assert!((got - value).abs() <= 0.51 * unit, "{src} = {got}, printed {want}");
}

fn missing(list: &[&str]) {
    for src in list {
        assert!(ev(src).is_nan(), "{src} = {}", ev(src));
    }
}

#[test]
fn remainders_give_the_printed_numbers() {
    for (src, want) in [
        ("rmod(4.5, 2)", 0.5),
        ("rmod(-4.5, 2)", -0.5),
        ("rmod2(-4.5, 2)", 1.5),
        ("mod(5, 3)", 2.0),
        ("mod(5, -3)", 2.0),
        ("mod(-5, 3)", -2.0),
        ("mod(16, 7)", 2.0),
        ("mod(13, 2)", 1.0),
        ("mod2(5, -3)", -1.0),
        // Whole-number arguments: cut toward zero. The operator % stays a remainder of real numbers.
        ("mod(7.9, 3.9)", 1.0),
        ("mod2(-7.9, 3)", 2.0),
        ("7.5 % 2", 1.5),
    ] {
        assert_eq!(ev(src), want, "{src}");
    }
    printed("rmod(4.2, 1.3)", "0.3");
    missing(&["mod(5, 0)", "mod(5, 0.9)", "mod2(5, 0)", "rmod(5, 0)", "rmod2(5, 0)", "rmod(na(), 2)", "mod2(5, na())"]);
    for zero in ["mod(-6, 3)", "rmod(-6, 3)", "rmod2(-6, 3)", "frac(-2)"] {
        assert!(ev(zero) == 0.0 && ev(zero).is_sign_positive(), "{zero} is not -0");
    }
}

#[test]
fn ceil_and_floor_take_a_multiple() {
    for (src, want) in [
        ("ceil(2.9714, 2)", 4.0),
        ("ceil(2.9714)", 3.0),
        ("ceil(-2.9714, -2)", -4.0),
        ("ceil(-2.9714, 2)", -2.0),
        ("ceil(2.5, 2)", 4.0),
        ("ceil(-2.5, 2)", -2.0),
        ("floor(2.9714, 2)", 2.0),
        ("floor(2.9714)", 2.0),
        ("floor(-2.9714, -2)", -2.0),
        ("floor(-24.4, 5)", -25.0),
        ("floor(-24.4, -5)", -20.0),
        // One argument: the step is 1.
        ("ceil(-2.5)", -2.0),
        ("floor(-2.5)", -3.0),
        // A step of 0 gives 0.
        ("ceil(3, 0)", 0.0),
        ("floor(-3, 0)", 0.0),
        ("ceil(0, -2)", 0.0),
        // Multiples are found in decimal: 1.1 / 0.1 is a little more than 11 in binary.
        ("ceil(1.1, 0.1)", 1.1),
        ("floor(0.3, 0.1)", 0.3),
        ("ceil(0.31, 0.1)", 0.4),
        // A step far below the digits of x, and far above x.
        ("ceil(1e300, 1e-300)", 1e300),
        ("ceil(1e-300, 5)", 5.0),
        ("floor(1e-300, 5)", 0.0),
    ] {
        assert_eq!(ev(src), want, "{src}");
    }
    missing(&["ceil(2.5, -2)", "floor(2.5, -2)", "ceil(na(), 2)", "floor(1, na())"]);
}

#[test]
fn rounding_is_decimal_with_halves_away_from_zero() {
    for (src, want) in [
        ("round(1.156, 1)", 1.2),
        ("round(1.156, 0)", 1.0),
        ("round(2.55, 1)", 2.6),
        // Excel's numbers; `x * 100` in binary gave 1 and 0.28.
        ("round(1.005, 2)", 1.01),
        ("round(0.285, 2)", 0.29),
        ("round(-1.005, 2)", -1.01),
        ("round(1.0049999, 2)", 1.0),
        ("round(1250, -2)", 1300.0),
        ("round(49, -2)", 0.0),
        ("round(5e-324, 400)", 5e-324),
        ("round(1e300, 5)", 1e300),
        ("round(9.995, 2)", 10.0),
        ("prec(1234567, 3)", 1230000.0),
        ("prec(-0.0012355, 4)", -0.001236),
        ("prec(9.99, 1)", 10.0),
        ("prec(1.5, 20)", 1.5),
        ("prec(0, 3)", 0.0),
    ] {
        assert_eq!(ev(src), want, "{src}");
    }
    missing(&["prec(1.5, 0)", "prec(na(), 2)", "prec(1.5, na())", "round(1.5, na())", "round(na(), 1)"]);
    assert_eq!(round_decimals(2.675, 2), 2.68);
    assert!(round_decimals(-0.001, 2).is_sign_positive(), "no -0");
}

#[test]
fn counting_functions_give_the_printed_numbers() {
    for (src, want) in [
        ("factdouble(5)", 15.0),
        ("factdouble(6)", 48.0),
        ("factdouble(0)", 1.0),
        ("factdouble(1)", 1.0),
        ("combine(4, 2)", 6.0),
        ("combine(8, 2)", 28.0),
        ("combina(4, 2)", 10.0),
        ("combina(8, 2)", 36.0),
        ("permut(4, 2)", 12.0),
        ("permut(8, 2)", 56.0),
        ("permutationa(4, 2)", 16.0),
        ("permutationa(8, 2)", 64.0),
        ("gcd(48, 180)", 12.0),
        ("gcd(360, 15)", 15.0),
        ("gcd(12, 18, 27, 33, 3, 3, 3, 3, 3, 3, 3, 9)", 3.0),
        ("gcd(-4, 0)", 4.0),
        ("frac(-3.75)", -0.75),
        ("combine(5.9, 5)", 1.0),
        ("combine(5, 0)", 1.0),
        ("combina(2, 5)", 6.0),
        ("combine(1e15, 1)", 1e15),
        ("combine(1e15, 1e15 - 1)", 1e15),
        // Exact although the products on the way pass 2^53.
        ("combine(56, 28)", 7_648_690_600_760_440.0),
    ] {
        assert_eq!(ev(src), want, "{src}");
    }
    printed("frac(3.1415)", "0.1415");
    // Origin prints 0.0034559580998446 and 0.0057565053651536 (14 digits). Those are the digits of a plain exp(x) - 1;
    // the function is meant to be accurate, and mpmath gives the numbers below, one unit away in the last printed digit.
    printed("expm1(0.00345)", "0.00345595809984447");
    printed("expm1(0.00574)", "0.00575650536515366");
    printed("exp(0.00345) - 1", "0.0034559580998446");
    printed("exp(0.00574) - 1", "0.0057565053651536");
    // The page adds the 1 itself: this is ln(1 + x).
    printed("ln1p(1 + 10^-24)", "0.69314718055995");
    printed("ln1p(1 - 10^-10)", "0.69314718050995");
    missing(&[
        "factdouble(300)",
        "factdouble(-1)",
        "combine(2, 3)",
        "combine(-2, 1)",
        "permut(2, 3)",
        "combine(1e9, 5e8)",
        "permut(171, 171)",
        "permutationa(10, 400)",
        "gcd(3, na())",
        "ln1p(-1)",
        "ln1p(-2)",
        "expm1(1000)",
    ]);
}

#[test]
fn trigonometric_functions_give_the_printed_numbers() {
    for (src, want) in [
        ("cot(10)", "1.5423510453569"),
        ("csc(-10)", "1.8381639608897"),
        ("secant(10)", "-1.1917935066879"),
        ("sech(10)", "9.0799859337817E-5"),
        ("csch(-10)", "-9.0799859712122E-5"),
        ("coth(-0.909)", "-1.3876"),
        ("acot(-1)", "2.3561944901923"),
        ("acot(-10)", "3.0419240010986"),
        ("acsc(5)", "0.20135792079033"),
        ("asec(1)", "0"),
        ("acoth(5)", "0.203"),
        ("acsch(-10)", "-0.0998"),
        ("asech(0.5)", "1.31696"),
        ("angle(1, 1)", "0.78539816339745"),
        ("angle(1, -1)", "5.4977871437821"),
    ] {
        printed(src, want);
    }
    assert_eq!((ev("coth(800)"), ev("coth(-800)")), (1.0, -1.0));
    missing(&[
        "cot(0)",
        "csc(0)",
        "csch(0)",
        "coth(0)",
        "sech(711)",
        "csch(-711)",
        "acsc(0.5)",
        "asec(-0.5)",
        "acoth(1)",
        "acoth(0.5)",
        "acsch(0)",
        "acsch(1e154)",
        "asech(0)",
        "asech(1.5)",
        "asech(-1)",
        "angle(0, 0)",
        "asec(na())",
        "acot(na())",
    ]);
}

#[test]
fn angles_and_distances_give_the_printed_numbers() {
    printed("angleint1(1, 1, 3, 3, 1)", "45");
    printed("angleint2(1, 1, 3, 3, 5, 7, 6, 9, 0)", "0.32175055439664");
    printed("angleint2(0, 0, 1, 0, 0, 1, 0, 0, 1, 1)", "90");
    printed("distance3d(1, 1, 1, 3, 3, 3)", "3.4641016151378");
    printed("haversinedistance(120, 30, 0, -60, 5000)", "11388.7402734106");
    let near = |src: &str, want: f64| assert!((ev(src) - want).abs() < 1e-12, "{src} = {}", ev(src));
    // A line has no direction, the way from one point to the next has one.
    near("angleint1(3, 3, 1, 1, 1)", 45.0);
    near("angleint1(3, 3, 1, 1, 1, 1)", 225.0);
    near("angleint1(0, 5, 0, 1, 1)", 90.0);
    near("angleint1(0, 0, 1, -1, 1)", -45.0);
    // From +45 to -45 degrees: -90 is the same line as 90; as a turn it is 270.
    near("angleint2(0, 0, 1, 1, 0, 0, 1, -1, 1)", 90.0);
    near("angleint2(0, 0, 1, 1, 0, 0, 1, -1, 1, 1)", 270.0);
    near("haversinedistance(pi/2, 0, 0, 0, 2, 0)", std::f64::consts::PI);
    missing(&["angleint1(1, 1, 1, 1)", "angleint2(0, 0, 1, 1, 2, 2, 2, 2)", "haversinedistance(0, 0, 1, 1, -5)"]);
}

#[test]
fn bit_operations_give_the_printed_numbers() {
    for (src, want) in [
        ("bitand(1, 7)", 1.0),
        ("bitor(1, 7)", 7.0),
        ("bitxor(1, 7)", 6.0),
        ("bitlshift(100, 2)", 400.0),
        ("bitlshift(10, 4)", 160.0),
        ("bitrshift(100, 2)", 25.0),
        ("bitrshift(4, 2)", 1.0),
        ("bitlshift(100, -2)", 25.0),
        ("bitrshift(100, -2)", 400.0),
        ("bitrshift(100, 80)", 0.0),
        ("bitlshift(0, 80)", 0.0),
        ("bitand(-1, 255)", 255.0),
        ("xor(1 > 0, 7 > 2)", 0.0),
        ("xor(1 < 0, 7 < 2)", 0.0),
        ("xor(1 > 0, 7 < 2)", 1.0),
    ] {
        assert_eq!(ev(src), want, "{src}");
    }
    missing(&["bitand(1, na())", "bitlshift(-1, 2)", "bitlshift(1, 63)", "bitor(1e19, 1)"]);
    let (i, j) = ("hex(\"F1101010101\")", "hex(\"F2010101011\")");
    for (src, want) in [
        (format!("dec2hex(bitand({i}, {j}), 12)$"), "0F0000000001"),
        (format!("dec2hex(bitor({i}, {j}), 12)$"), "0F3111111111"),
        (format!("dec2hex(bitxor({i}, {j}), 12)$"), "003111111110"),
        (format!("dec2hex(bitlshift({i}, 3), 12)$"), "788808080808"),
        (format!("dec2hex(bitrshift({i}, 3), 12)$"), "01E220202020"),
    ] {
        assert_eq!(text(&src), want, "{src}");
    }
}

#[test]
fn number_systems_give_the_printed_texts_and_numbers() {
    for (src, want) in [
        ("base(34, 2)$", "100010"),
        ("base(5248123, 16)$", "50147B"),
        ("base(5035996273705, 10, 16)$", "0000002147483647"),
        ("base(0, 2)", "0"),
        ("dec2bin(9)$", "1001"),
        ("dec2bin(-1)$", "1111111111"),
        ("dec2bin(-512)$", "1000000000"),
        ("dec2hex(-28)$", "FFFFFFE4"),
        ("dec2hex(12)$", "C"),
        ("dec2hex(305402130, 16)$", "0000000012341112"),
        ("dec2hex(305402130, 2)$", "12341112"),
        ("dec2hex(-3000000000)$", "FFFFFFFF4D2FA200"),
        // Out of range: an empty text.
        ("dec2bin(512)", ""),
        ("dec2bin(-513)", ""),
        ("base(-3, 2)", ""),
        ("base(3, 1)", ""),
        ("base(3, 37)", ""),
        ("base(3, 2, 1000)", ""),
        ("dec2hex(na())", ""),
    ] {
        assert_eq!(text(src), want, "{src}");
    }
    for (src, want) in [
        ("decimal(100, 2)", 4.0),
        ("decimal(\"Origin\", 36)", 1_497_399_071.0),
        ("decimal(\"OriginLab\", 36)", 69_862_651_084_163.0),
        ("bin2dec(1001)", 9.0),
        ("bin2dec(\"1111111111\")", -1.0),
        ("bin2dec(1111111111)", -1.0),
        ("bin2dec(\"111111111\")", 511.0),
        ("hex2dec(\"2B\")", 43.0),
        ("hex2dec(\"FE4\")", 4068.0),
        ("hex2dec(\"0x12312340002\")", 1_250_140_880_898.0),
        ("hex2dec(\"12312340002\")", 1_250_140_880_898.0),
        ("hex2dec(\"FFFFFFFFFFFFFFFF\")", -1.0),
        ("hex(\"A2\")", 162.0),
    ] {
        assert_eq!(ev(src), want, "{src}");
    }
    missing(&[
        "decimal(\"12\", 2)",
        "decimal(\"\", 2)",
        "decimal(\"-1\", 10)",
        "decimal(\"1\", 40)",
        "decimal(1.5, 10)",
        "bin2dec(\"10000000000\")",
        "hex2dec(\"xyz\")",
        "hex2dec(\"+1\")",
        "hex2dec(\"0x\")",
        "hex2dec(\"FFFFFFFFFFFFFFFFF\")",
    ]);
}

#[test]
fn number_systems_and_units_read_columns() {
    let bin = [1001.0, 1_111_111_111.0, f64::NAN];
    let host = SimpleHost::new().short("A", &bin);
    let rows = |src: &str| Expr::parse(src).unwrap().eval_rows(&host, 3).unwrap();
    let v = rows("bin2dec(col(A))");
    assert_eq!(v[..2], [9.0, -1.0], "every digit of the number is read");
    assert!(v[2].is_nan());
    assert_eq!(rows("convert(col(A), \"m\", \"km\")")[0], 1.001);
    assert_eq!(rows("product(col(A)[1:2])"), [1001.0 * 1_111_111_111.0; 3]);
}

#[test]
fn units_give_the_printed_numbers() {
    for (src, want) in [
        ("convert(2011, \"yr\", \"day\")", 734_517.75),
        ("convert(1, \"W\", \"C\")", -1.0),
        ("convert(273, \"K\", \"F\")", 31.73),
        // Exact although 0.3048 / 0.0254 is 12.000000000000002.
        ("convert(1, \"ft\", \"in\")", 12.0),
        ("convert(100, \"C\", \"F\")", 212.0),
        ("convert(-40, \"C\", \"F\")", -40.0),
        ("convert(80, \"Reau\", \"C\")", 100.0),
        ("convert(5, \"kibyte\", \"bit\")", 40960.0),
        // The prefix of a square is squared.
        ("convert(1, \"km2\", \"ha\")", 100.0),
        // A name of the table wins over a prefix: ft is no femto, ha no hecto-something, mn a minute.
        ("convert(1, \"mn\", \"sec\")", 60.0),
        ("convert(1, \"har\", \"m2\")", 10_000.0),
        // Unit names keep their case, units without metric prefixes take none, different kinds do not mix.
        ("convert(1, \"M\", \"m\")", -1.0),
        ("convert(1, \"kft\", \"m\")", -1.0),
        ("convert(1, \"kibm\", \"m\")", -1.0),
        ("convert(1, \"kiW\", \"W\")", -1.0),
        ("convert(1, \"\", \"m\")", -1.0),
        ("convert(na(), \"m\", \"W\")", -1.0),
    ] {
        assert_eq!(ev(src), want, "{src}");
    }
    // Every prefix of a square, although the square of a yotta leaves 128 bits.
    for (prefix, tens) in "YZEPTGMkhedcmunpfazy"
        .chars()
        .zip([24, 21, 18, 15, 12, 9, 6, 3, 2, 1, -1, -2, -3, -6, -9, -12, -15, -18, -21, -24])
    {
        for (from, to, tens) in
            [(prefix.to_string(), String::new(), 2 * tens), (String::new(), prefix.into(), -2 * tens)]
        {
            let got = ev(&format!("convert(1, \"{from}m2\", \"{to}m^2\")"));
            let want: f64 = format!("1e{tens}").parse().unwrap();
            assert!((got / want - 1.0).abs() < 4e-16, "{from}m2 in {to}m2: {got}");
        }
        assert_eq!(ev(&format!("convert(1, \"{prefix}m2\", \"km\")")), -1.0, "{prefix}m2 is no length");
    }
    assert_eq!(ev("convert(3, \"Ym2\", \"Zm2\")"), 3e6);
    let widest = ev("convert(1, \"Yly2\", \"yang2\")");
    assert!((widest / 8.950_542_107_481_893e147 - 1.0).abs() < 1e-14, "{widest}");
    // No step on the way overflows: 1e300 ly2 in Ym2.
    let far = ev("convert(1e300, \"ly2\", \"Ym2\")");
    assert!((far / 8.950_542_107_481_893e283 - 1.0).abs() < 1e-14, "{far}");
    printed("convert(10, \"kJ\", \"EeV\")", "62415.097523028");
    missing(&["convert(na(), \"m\", \"km\")"]);
    // Past the exact fractions the result is still right.
    let far = ev("convert(1e30, \"Yly\", \"ym\")");
    assert!((far / 9.460_730_472_580_8e93 - 1.0).abs() < 1e-14, "{far}");
}

#[test]
fn product_multiplies_in_any_order_of_size() {
    let run = |a: &[f64]| Expr::parse("product(col(A))").unwrap().eval(&SimpleHost::new().short("A", a)).unwrap();
    assert_eq!(run(&[2.0, f64::NAN, -3.0, 0.5]), -3.0);
    assert_eq!(run(&[4.0, 0.0]), 0.0);
    let v = run(&[1e200, 1e200, 1e-300, 1e-100]);
    assert!((v - 1.0).abs() < 1e-14, "{v}");
    let v = run(&[1e-200, 1e-200, 1e300]);
    assert!((v / 1e-100 - 1.0).abs() < 1e-14, "{v}");
    assert!(run(&[1e200, 1e200]).is_nan(), "overflow is missing");
    assert_eq!(run(&[1e-200, 1e-200]), 0.0);
    assert!(run(&[f64::NAN]).is_nan() && run(&[]).is_nan());
}

#[test]
fn a_wrong_number_of_arguments_says_what_is_expected() {
    let error = |src: &str| Expr::parse(src).unwrap_err().to_string();
    assert!(error("floor()").contains("1 or 2 arguments"), "{}", error("floor()"));
    assert!(error("angleint1(1)").contains("4 to 6 arguments"), "{}", error("angleint1(1)"));
    assert!(error("gcd(1)").contains("at least 2 arguments"), "{}", error("gcd(1)"));
    assert!(error("base(1)").contains("2 or 3 arguments"), "{}", error("base(1)"));
    assert!(error("product(3)").contains("needs a column"), "{}", error("product(3)"));
}
