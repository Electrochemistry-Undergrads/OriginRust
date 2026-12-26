use super::*;

/// The value the page writes as 12345.67890 and so on.
const PI_DIGITS: f64 = 71.463_786_517_637_25;

fn show(code: &str, v: f64) -> String {
    parse(code).unwrap_or_else(|e| panic!("{code}: {e}")).format(v, Rules::Display)
}

/// Every example of OriginLab's published page "Custom Numeric Formats". Where Origin draws a raised
/// exponent or a cross, the page's text copy has plain characters.
#[test]
fn the_published_examples() {
    let cases: &[(&str, f64, &str)] = &[
        ("*5", PI_DIGITS, "71.464"),
        (".5", PI_DIGITS, "71.46379"),
        ("*5*", 30.95010, "30.95"),
        (".3*", 30.95010, "30.95"),
        (".2,", 12345.67890, "12,345.68"),
        ("P*5", 12345.67890, "1.2346×10⁴"),
        ("S*5", 12345.67890, "1.2346E+04"),
        ("S.5", 12345.67890, "1.23457E+04"),
        ("S.5#", 12345.67890, "1.23457"),
        ("E*5", 12345.67890, "12.346k"),
        ("E.5", 12345.67890, "12.34568k"),
        ("2.32", 4294967296.0, "1×2³²"),
        ("L.2", 1096.6331584282, "1.00×e⁷"),
        ("#2", 1.0, "01"),
        ("###", 12.0, "012"),
        ("##+##", 12345.67890, "123+46"),
        ("#+##M", 12345.67890, "123+46M"),
        ("+.2", 71.4637865176, "+71.46"),
        ("# ##/##", 71.4637865, "71 32/69"),
        ("# #/8", 71.4637865, "71 4/8"),
        ("#%", 0.714637865176373, "71%"),
        ("#.##%", 0.021, "2.1%"),
        ("#.00%", 0.021, "2.10%"),
        ("#.0%", 0.021, "2.1%"),
        ("#.####%", 0.714637865176373, "71.4638%"),
        ("* \"pi\"", 1.0, "0.31831π"),
        ("#/4 \"pi\"", 1.0, "π/4"),
        ("#/# \"pi\"", 1.0, "π/3"),
        ("\"$\".2", 71.4637865176, "$71.46"),
        ("*3 \"km\"", 71.4637865176, "71.5 km"),
        ("DMS", 42.3251, "42°19'30\""),
        ("DMF", 42.3251, "42 19 30"),
        ("D MD3 NS", 42.3251, "42° 19.506 N"),
        ("D MD3 EW", -72.6412, "72° 38.472 W"),
        ("D MD3", -72.6412, "-72° 38.472"),
        ("D MD3 NSB", 42.3251, "N 42° 19.506"),
        ("D MD3 EWB", -72.6412, "W 72° 38.472"),
        ("D3 NS", 42.3251, "42.325° N"),
        ("D3 EW", -72.6412, "72.641° W"),
        ("D0", 2459858.7532012, "10/6/2022"),
        ("D2", 2459858.7532012, "Oct 6"),
        ("D3", 2459858.7532012, "10/6"),
        ("D4", 2459858.7532012, "6"),
        ("D5", 2459858.7532012, "Thu"),
        ("D6", 2459858.7532012, "T"),
        ("D7", 2459858.7532012, "2022"),
        ("D8", 2459858.7532012, "22"),
        ("T0", 2459858.7532012, "18:04"),
        // The page prints 26 seconds here, but the time it gives is 18:04:36.58.
        ("DMM-dd-yyyy HH:mm:ss", 2459858.7532012, "10-06-2022 18:04:37"),
        ("TDDD:HH:mm:ss:##", 2459858.7532012, "2459858:18:04:36:58"),
        ("CM0", 12.0, "Dec"),
        ("CM1", 12.0, "December"),
        ("CM2", 12.0, "D"),
        ("CD0", 6.0, "Sat"),
        ("CD1", 6.0, "Saturday"),
        ("CD2", 6.0, "S"),
        ("%x", 16777215.0, "ffffff"),
        ("%X", 16777215.0, "FFFFFF"),
        ("%#x", 16777215.0, "0xffffff"),
        ("%#08x", 16777215.0, "0xffffff"),
        ("%#010x", 16777215.0, "0x00ffffff"),
        ("%#014I64X", 16777215.0, "0X000000FFFFFF"),
    ];
    let bad: Vec<String> = cases
        .iter()
        .filter(|(c, v, want)| show(c, *v) != *want)
        .map(|(c, v, want)| format!("{c} of {v}: {} (page: {want})", show(c, *v)))
        .collect();
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
fn signs_missing_values_and_edges() {
    assert_eq!(show("-.1", -2.0), "\u{2212}2.0");
    assert_eq!(show("-+.1", 2.0), "+2.0");
    assert_eq!(show("+.1", 0.0), "0.0");
    assert_eq!(show(".2", f64::NAN), "--");
    assert_eq!(show("#%", f64::INFINITY), "inf");
    assert_eq!(show("#%", -0.001), "0%");
    assert_eq!(show("##", -0.2), "00");
    assert_eq!(show("##+##", 42.0), "00+42");
    assert_eq!(show("# ##/##", -0.25), "-1/4");
    assert_eq!(show("# ##/##", 2.999), "3");
    assert_eq!(show("# #/8", -71.99), "-72");
    assert_eq!(show("#/8", 1.5), "12/8");
    assert_eq!(show("#/4 \"pi\"", -3.0 * PI / 4.0), "-3π/4");
    assert_eq!(show("#/# \"pi\"", 2.0 * PI), "2π");
    assert_eq!(show("* \"pi\"", 0.0), "0");
    assert_eq!(show("2.2", 0.0), "0");
    // -0.375 is -1.5 x 2^-2, and 1.5 without decimals is 2, so the power moves up.
    assert_eq!(show("2.0", -0.375), "-1×2⁻¹");
    assert_eq!(show("DMS", 1.999999999), "2°00'00\"");
    assert_eq!(show("%x", -1.0), "ffffffff");
    assert_eq!(show("P*2", 1e-300), "1.0×10⁻³⁰⁰");
    assert_eq!(show(".2,", -1234567.891), "-1,234,567.89");
    for v in [1e300, -1e300, 1e-300, f64::MIN_POSITIVE, 5e-324] {
        for code in ["2.3", "L.3", "# ##/##", "#/# \"pi\"", "##", "#.00%", "DMS", "D0", "E*3"] {
            assert!(!show(code, v).contains("NaN"), "{code} of {v}");
        }
    }
}

#[test]
fn strings_that_are_not_formats_are_refused_with_a_reason() {
    for code in [
        "",
        "abc",
        "0.00",
        "%",
        "*0",
        "*16",
        ".16",
        "#/",
        "# # #",
        "##+",
        "#.#0%",
        "\"$\"",
        "\"x",
        ".2?",
        "D*3",
        "CM3",
        "D20",
        "%y",
        "pi \"pi\"",
    ] {
        let why = parse(code).expect_err(code);
        assert!(!why.is_empty(), "{code}");
    }
}

#[test]
fn the_closest_fraction() {
    // Python's `Fraction(x).limit_denominator(max)` gives these.
    assert_eq!(gcd_free_best(0.4637865, 99), (32, 69));
    assert_eq!(gcd_free_best(1.0 / PI, 9), (1, 3));
    assert_eq!(gcd_free_best(0.5, 9), (1, 2));
    assert_eq!(gcd_free_best(0.0, 9), (0, 1));
    // Random values, the answers from the same Python method.
    for (x, max, n, d) in [
        (0.13436424411240122, 9, 1, 7),
        (0.2550690257394217, 9999, 2365, 9272),
        (0.7609624449125756, 9999, 3384, 4447),
        (0.651592972722763, 99, 43, 66),
        (0.0938595867742349, 9, 1, 9),
        (0.8933170425576351, 9999, 8047, 9008),
        (0.43276706790505337, 9, 3, 7),
        (0.6958328667684435, 999, 167, 240),
        (0.7215400323407826, 99, 57, 79),
        (0.5911534350013039, 9, 3, 5),
        (0.9014274576114836, 9, 8, 9),
        (0.022322111021323865, 999999, 6863, 307453),
        (0.009204938554384978, 9999, 91, 9886),
        (0.6864838541790798, 9999, 2829, 4121),
        (0.7258526014465152, 999999, 542622, 747565),
        (0.22169166627303505, 9999, 325, 1466),
        (0.9391670189485866, 999999, 46655, 49677),
        (0.23308445025757263, 99, 17, 73),
        (0.6768485398499744, 9999, 3213, 4747),
        (0.9522444552911937, 9, 1, 1),
        (0.4161799388943461, 999999, 26293, 63177),
        (0.9221885624698875, 9, 8, 9),
        (0.1859062658947177, 999, 124, 667),
        (0.12088995980580641, 999, 114, 943),
        (0.8955753946414917, 999999, 73130, 81657),
        (0.9364405867994596, 9999, 221, 236),
        (0.5077172505113161, 99, 33, 65),
        (0.3033685109329176, 999999, 263633, 869019),
        (0.9734514048880264, 9999, 110, 113),
        (0.8461974184283128, 999999, 267406, 316009),
        (0.39335362306983956, 9, 2, 5),
        (0.48022697301760287, 9999, 2793, 5816),
        (0.4143139993007743, 99, 29, 70),
        (0.36712383142708804, 999, 134, 365),
        (0.0864675897282483, 999999, 5021, 58068),
        (0.10793126209409987, 99, 4, 37),
        (0.5209384176131452, 9999, 4441, 8525),
        (0.37052266664574673, 9, 3, 8),
        (0.4693201411030239, 999, 283, 603),
        (0.703382088603836, 999999, 356486, 506817),
    ] {
        assert_eq!(gcd_free_best(x, max), (n, d), "{x} {max}");
    }
}

/// The degree forms of OriginLab's "Converting Numeric to String" (`D[<space>]M[S][F][n]`).
#[test]
fn degrees_minutes_and_seconds_by_their_letters() {
    for (code, want) in [
        ("DMS", "37°20'33\""),
        ("D MS", "37° 20' 33\""),
        ("DMSF", "37 20 33"),
        ("DMF1", "37 20.6"),
        // Argos's reading of the pattern for the forms the page does not print.
        ("DM", "37°21'"),
        ("D M", "37° 21'"),
        ("DM1", "37°20.6'"),
        ("DMS2", "37°20'33.18\""),
        ("D MSF", "37 20 33"),
        ("DMF", "37 20 33"),
    ] {
        assert_eq!(show(code, 37.34255), want, "{code}");
        assert!(!parse(code).unwrap().meaning().is_date_time(), "{code}");
    }
    assert_eq!(show("DMS", -0.5), "-0°30'00\"");
    // The second M makes a date.
    for code in ["DMM-dd-yyyy", "DMM", "DM-d", "DMs"] {
        assert!(parse(code).unwrap().meaning().is_date_time(), "{code}");
    }
}

#[test]
fn a_power_has_a_mantissa_from_one_when_its_places_tell() {
    assert_eq!(show("2.10", 4_294_967_295.0), "1.9999999995×2³¹");
    assert_eq!(show("2.10", 2_147_483_647.0), "1.9999999991×2³⁰");
    assert_eq!(show("L.10", 2.718_281_827_9), "2.7182818279×e⁰");
    assert_eq!(show("2.2", 4_294_967_295.0), "1×2³²");
    assert_eq!(show("L.2", std::f64::consts::E), "1.00×e¹");
    assert_eq!(show("2.3", 5e-324), "1×2⁻¹⁰⁷⁴");
}

#[test]
fn percent_rounds_the_decimal_not_the_binary_product() {
    for (code, v, want) in [
        ("#%", 0.285, "29%"),
        ("#%", 0.145, "15%"),
        ("#%", 0.575, "58%"),
        ("#%", -0.285, "-29%"),
        ("#.000000%", -99_456_344.284_142_21, "-9945634428.414221%"),
        ("#.0%", 5e-7, "0.0%"),
        ("#%", 12.0, "1200%"),
    ] {
        assert_eq!(show(code, v), want, "{code} of {v}");
    }
}

#[test]
fn text_keeps_the_separators_of_large_numbers() {
    let text = |v: f64| parse(".2,").unwrap().format(v, Rules::Text);
    assert_eq!(text(12_345_678.9), "12,345,678.90");
    assert_eq!(text(-1_234_567.0), "-1,234,567.00");
    assert_eq!(text(12345.6789), "12,345.68");
}

#[test]
fn only_text_holds_a_whole_number_in_32_bits() {
    let text = |code: &str, v: f64| parse(code).unwrap().format(v, Rules::Text);
    assert_eq!(show("##", 3e9), "3000000000");
    assert_eq!(show("##+##", -3e9), "-30000000+00");
    assert_eq!(show("#2", 1e20), "100000000000000000000");
    assert_eq!(show("##", 2.5), "03");
    assert_eq!(text("##", 1e15), "2147483647");
}

#[test]
fn the_excel_forms() {
    let code = |c: &str| parse(c).unwrap().excel_code();
    for (c, want) in [
        (".2", "0.00"),
        (".0,", "#,##0"),
        ("#.0%", "0.0%"),
        ("#%", "0%"),
        ("S.3", "0.000E+00"),
        ("###", "000"),
        ("*3 \"km\"", ""),
        ("\"$\".2", "\"$\"0.00"),
        ("+.1", "+0.0;-0.0;0.0"),
        ("#.##%", ""),
        ("# #/8", ""),
    ] {
        assert_eq!(code(c).unwrap_or_default(), want, "{c}");
    }
}

/// A calendar date is a `D` form. A `T` form that has a `D` in it (an elapsed time counting days) is a time.
#[test]
fn the_meaning_of_a_format_is_that_of_its_form() {
    let (time, elapsed) = (Meaning::Time { elapsed: false }, Meaning::Time { elapsed: true });
    for (code, want) in [
        ("Dyyyy-MM-dd", Meaning::Date),
        ("D0", Meaning::Date),
        ("D6", Meaning::Date),
        ("D17", Meaning::Date),
        ("Dyyyy'Hms'", Meaning::Date),
        ("DHH:mm", Meaning::DateTime),
        ("D9", Meaning::DateTime),
        ("TDDD:HH", elapsed),
        ("TDDD:HH:mm:ss:##", elapsed),
        ("T12", elapsed),
        ("THH:mm \"Day\"", time),
        ("\"D \"THH:mm", time),
        ("T0", time),
        ("THH:mm:ss.##", time),
        ("CM0", Meaning::Month),
        ("CD2", Meaning::Weekday),
        (".2", Meaning::Number),
        ("DMS", Meaning::Number),
    ] {
        assert_eq!(parse(code).unwrap().meaning(), want, "{code}");
    }
}

/// The format of an axis over a column, for ticks that the column's own format cannot tell apart.
#[test]
fn ticks_that_a_date_or_time_format_cannot_tell_apart_get_another() {
    // From a midnight on `span` days in steps of `step` days.
    let d = 2_461_350.0;
    let (h, m, s) = (1.0 / 24.0, 1.0 / 1440.0, 1.0 / 86_400.0);
    for (code, first, span, step, want) in [
        ("Dyyyy-MM-dd", d, 20.0, 5.0, None),
        ("Dyyyy-MM-dd", d, 2.0, 12.0 * h, Some("Dyyyy-MM-dd HH:mm")),
        ("Dyyyy-MM-dd", d, 0.5, 3.0 * h, Some("THH:mm")),
        ("Dyyyy-MM-dd", d, 4.0 * m, m, Some("THH:mm")),
        ("Dyyyy-MM-dd", d, 40.0 * s, 10.0 * s, Some("THH:mm:ss")),
        ("Dyyyy-MM-dd", d, 4.0 * s, s, Some("THH:mm:ss")),
        ("Dyyyy-MM-dd", d, 1.0 * s, 0.2 * s, Some("THH:mm:ss.###")),
        ("Dyyyy-MM-dd HH:mm", d, 2.0, 12.0 * h, None),
        ("Dyyyy-MM-dd HH", d, 2.0, 30.0 * m, Some("Dyyyy-MM-dd HH:mm")),
        ("Dyyyy-MM-dd'T'HH", d, 2.0, 30.0 * m, Some("Dyyyy-MM-dd'T'HH:mm")),
        ("Dyyyy-MM-dd HH:mm", d, 1.0 * m, 15.0 * s, Some("THH:mm:ss")),
        // An open quote does not take in the time.
        ("Dyyyy-MM-dd'T", d, 2.0, 12.0 * h, Some("Dyyyy-MM-dd'T' HH:mm")),
        // A month or a year does not name the day. Steps of days repeat it, as the built-in formats do.
        ("DMMM", d, 60.0, 10.0, None),
        ("DMMM", d, 2.0, 12.0 * h, Some("DM/d/yyyy HH:mm")),
        ("DMMM HH:mm", d, 2.0, 12.0 * h, Some("DM/d/yyyy HH:mm")),
        ("Dyyyy HH:mm", d, 2.0, 12.0 * h, Some("DM/d/yyyy HH:mm")),
        ("DMMM yyyy HH:mm", d, 2.0, 12.0 * h, Some("DM/d/yyyy HH:mm")),
        ("DMMM HH:mm", d, 0.5, 3.0 * h, None),
        ("Dddd HH:mm", d, 2.0, 12.0 * h, None),
        ("D6", d, 2.0, 12.0 * h, Some("Ddddd HH:mm")),
        ("DHH yyyy", d, 2.0, 30.0 * m, Some("DM/d/yyyy HH:mm")),
        ("THH:mm", d, 0.5, 3.0 * h, None),
        ("THH:mm", d, 2.0, 12.0 * h, Some("DM/d/yyyy HH:mm")),
        ("Thh:mm tt", d, 2.0, 12.0 * h, Some("DM/d/yyyy hh:mm tt")),
        ("THH:mm", d, 5.0, 1.0, Some("DM/d/yyyy")),
        ("THH:mm", d, 1.0 * m, 15.0 * s, Some("THH:mm:ss")),
        ("THH:mm:ss", d, 4.0 * s, s, None),
        ("Tmm:ss", d, 0.5, 3.0 * h, Some("THH:mm")),
        ("Tmm:ss", d, 30.0 * m, 5.0 * m, None),
        ("Tss", d, 50.0 * s, 10.0 * s, None),
        ("Tss", d, 4.0 * m, m, Some("THH:mm")),
        ("Tss", d, 2.0 * m, 30.0 * s, Some("THH:mm:ss")),
        ("THH ss", d, 2.0 * m, 30.0 * s, Some("THH:mm:ss")),
        ("THH ss", d, 6.0 * h, h, None),
        // Numbers below 240 days are durations: `H` counts all their hours.
        ("THH:mm", 0.0, 5.0, 1.0, None),
        ("THH:mm", 0.0, 2.0, 12.0 * h, None),
        ("TDDD:HH", 0.0, 2.0, 12.0 * h, None),
        ("TDDD:HH", 0.0, 2.0 * h, 30.0 * m, Some("TDDD:HH:mm")),
        ("TDDD", 0.0, 2.0, 12.0 * h, Some("TDDD:HH:mm")),
        (".2", 0.0, 2.0, 0.5, None),
        ("CM0", 0.0, 2.0, 0.5, None),
    ] {
        let own = parse(code).unwrap();
        let new = own.for_ticks(first, first + span, step);
        let got = new.as_ref().map(|f| match &f.kind {
            Kind::DateTime { format, calendar } => format!("{}{format}", if *calendar { "D" } else { "T" }),
            other => panic!("{other:?}"),
        });
        assert_eq!(got.as_deref(), want, "{code} from {first}, {span} days in steps of {step}");
        if let Some(new) = new {
            // The new format tells the ticks apart and is not changed again.
            assert_eq!(new.for_ticks(first, first + span, step), None, "{code}");
            let n = (span / step).round() as i32;
            let ticks: Vec<f64> = (0..=n).map(|k| first + f64::from(k) * step).collect();
            let labels: std::collections::BTreeSet<String> = own.tick_labels(&ticks, step).into_iter().collect();
            assert_eq!(labels.len(), ticks.len(), "{code}: {labels:?}");
        }
    }
    // The text around the date stays, and noise in the last bits does not move midnight to the day before.
    let labels = |code: &str, ticks: &[f64], step| parse(code).unwrap().tick_labels(ticks, step);
    assert_eq!(labels("\"on \"Dd \" !\"", &[d, d + 0.5, d + 1.0], 0.5)[1..], ["on 6 12:00  !", "on 7 00:00  !"]);
    let before = f64::from_bits((d + 1.0).to_bits() - 1);
    assert_eq!(labels("Dd HH:mm", &[d, before], 0.5)[1], "7 00:00");
    assert_eq!(labels("Dd", &[d, before], 1.0)[1], "7");
    // A number too large to round is written as it is.
    assert_eq!(labels("THH:mm", &[0.0, 1e304], 1e304)[1], "1E304");
}
