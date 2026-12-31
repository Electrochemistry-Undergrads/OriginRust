//! The gage studies against the numbers that OriginLab prints in the pictures of its tutorials (app/tutorial-gg and the
//! Gage Linear Bias tutorial): every number of the crossed, the nested, the Type 1 and both linearity reports, to half a
//! unit of the last printed place, and the range constants (d2, d3 by integration against the control chart table).

use argos_calc::gage::{
    AnovaRow, GageOptions, GageRow, Linearity, LinearityOptions, RepeatabilityMethod, Resolution, Type1Options,
    crossed_components_from_ms, d2_star, integrated_range_moments, linearity, linearity_terms, nested_anova, range_df,
    range_moments, type1,
};
use argos_calc::qc;

fn near(got: f64, want: f64, tol: f64, what: &str) {
    assert!((got - want).abs() <= tol, "{what}: got {got}, printed {want}");
}

/// A number against its printed text, to half a unit of the last printed place. OriginLab's reports print five decimals and
/// leave the zeros at the end out (0.1123 is 0.11230), also before an exponent (6.16636E-4).
fn printed(got: f64, text: &str, what: &str) {
    let want: f64 = text.parse().unwrap();
    let power = text.split_once('E').map_or(0, |(_, e)| e.parse::<i32>().unwrap());
    near(got, want, 5.0e-6 * (1.0 + 1e-6) * 10f64.powi(power), what);
}

/// A p value against its printed text: half a unit of the last printed place, and the 2e-5 (relative) by which Origin's own p
/// values differ from the exact ones (measured in Origin 2016, docs/spec/statistics.md section 6).
fn printed_p(got: f64, text: &str, what: &str) {
    let want: f64 = text.parse().unwrap();
    let power = text.split_once('E').map_or(0, |(_, e)| e.parse::<i32>().unwrap());
    near(got, want, 5.0e-6 * 10f64.powi(power) + 2e-5 * want.abs(), what);
}

/// The rows of a Gage R&R table against the printed ones: name, VarComp, %Contribution, StdDev, Study Var, %Study Var and
/// (where the report has it) %Tolerance.
fn printed_table(rows: &[GageRow], want: &[(&str, &[&str])]) {
    let names: Vec<&str> = rows.iter().map(|r| r.name).collect();
    assert_eq!(names, want.iter().map(|(n, _)| *n).collect::<Vec<_>>());
    for (r, (name, numbers)) in rows.iter().zip(want) {
        let got = [Some(r.varcomp), r.contribution, Some(r.stddev), Some(r.study_var), r.study_pct, r.pct_tolerance];
        let heads = ["VarComp", "%Contribution", "StdDev", "Study Var", "%Study Var", "%Tolerance"];
        assert_eq!(got.iter().flatten().count(), numbers.len(), "{name}");
        for ((g, text), head) in got.iter().flatten().zip(*numbers).zip(heads) {
            printed(*g, text, &format!("{head} of {name}"));
        }
    }
}

/// The crossed report of the tutorial (picture `620px-CrossGageReport.png`): 10 parts, 3 operators, 3 trials, tolerance 20.
/// The inputs are the printed sums of squares over their degrees of freedom; every other number of the three tables follows.
#[test]
fn crossed_report_matches_the_printed_table() {
    let o = GageOptions { tolerance: Some(20.0), ..GageOptions::default() };
    let ms = (872.19816 / 9.0, 7.60535 / 2.0, 9.95361 / 18.0, 49.08773 / 60.0);
    let c = crossed_components_from_ms((10, 3, 3), ms, &o);
    let anova_row = |r: &AnovaRow, df: f64, ss: &str, ms: &str, what: &str| {
        assert_eq!(r.df, df, "DF of {what}");
        printed(r.ss, ss, &format!("SS of {what}"));
        printed(r.ms, ms, &format!("MS of {what}"));
    };
    // ANOVA with All Terms. The rounding of the printed sums of squares moves the F of Part by up to 9e-5.
    let all = c.all_terms.as_ref().expect("an ANOVA");
    let interaction = all.interaction.expect("the interaction");
    anova_row(&all.part, 9.0, "872.19816", "96.91091", "Part");
    near(all.part.f, 175.25269, 9e-5, "F of Part");
    printed_p(all.part.p, "1.15917E-15", "p of Part");
    anova_row(&all.operator, 2.0, "7.60535", "3.80267", "Operator");
    printed(all.operator.f, "6.87672", "F of Operator");
    printed_p(all.operator.p, "0.00604", "p of Operator");
    anova_row(&interaction, 18.0, "9.95361", "0.55298", "Part*Operator");
    printed(interaction.f, "0.67591", "F of Part*Operator");
    printed_p(interaction.p, "0.82062", "p of Part*Operator");
    anova_row(&all.repeatability, 60.0, "49.08773", "0.81813", "Repeatability");
    assert_eq!(all.total.df, 89.0);
    printed(all.total.ss, "938.84485", "SS of Total");
    // ANOVA with Terms for Gage Calculation: the interaction has p >= 0.05 and is left out.
    assert!(!c.interaction_kept);
    let used = c.for_gage.as_ref().unwrap();
    assert!(used.interaction.is_none());
    anova_row(&used.part, 9.0, "872.19816", "96.91091", "Part, reduced");
    // The rounding of the printed sums of squares moves these two F values by up to 1.2e-5 and 4e-6.
    near(used.part.f, 128.0298, 1.7e-5, "F of Part, reduced");
    printed_p(used.part.p, "5.92423E-43", "p of Part, reduced");
    anova_row(&used.operator, 2.0, "7.60535", "3.80267", "Operator, reduced");
    near(used.operator.f, 5.02374, 9e-6, "F of Operator, reduced");
    printed_p(used.operator.p, "0.00887", "p of Operator, reduced");
    anova_row(&used.repeatability, 78.0, "59.04134", "0.75694", "Repeatability, reduced");
    assert_eq!(used.total.df, 89.0);
    printed(used.total.ss, "938.84485", "SS of Total, reduced");
    printed_table(
        &c.table.rows,
        &[
            ("Total Gage R&R", &["0.85846", "7.43759", "0.92653", "5.5592", "27.27195", "27.79601"]),
            ("Repeatability", &["0.75694", "6.558", "0.87002", "5.22014", "25.6086", "26.10069"]),
            ("Reproducibility", &["0.10152", "0.87959", "0.31863", "1.91177", "9.37865", "9.55887"]),
            ("Operator", &["0.10152", "0.87959", "0.31863", "1.91177", "9.37865", "9.55887"]),
            ("Part-To-Part", &["10.68377", "92.56241", "3.2686", "19.61163", "96.20936", "98.05813"]),
            ("Part", &["10.68377", "92.56241", "3.2686", "19.61163", "96.20936", "98.05813"]),
            ("Total Variation", &["11.54224", "100", "3.39739", "20.38432", "100", "101.92161"]),
        ],
    );
    // Number of Distinct Categories: floor(1.41 * 3.2686 / 0.92653) = 4.
    assert_eq!(c.table.distinct_categories, Some(4));
}

/// The Type 1 study of the tutorial (picture `620px-Type_Graph.png`): reference 5, tolerance 0.1, K 20 %, 51 measurements
/// read to 0.001. The printed bias -4.90196E-4 is -25/51 thousandths, and the printed 19.9132 % makes the sum of squares of
/// the distances from 5 the whole number 563. Any 51 whole numbers with these two sums have the printed report; the ones
/// here are our own.
#[test]
fn type1_matches_the_printed_report() {
    // (thousandths from the reference, how many measurements)
    let counts = [
        (-8, 1),
        (-7, 2),
        (-6, 1),
        (-5, 3),
        (-4, 2),
        (-3, 5),
        (-2, 4),
        (-1, 6),
        (0, 4),
        (1, 9),
        (2, 7),
        (3, 1),
        (4, 3),
        (5, 1),
        (6, 2),
    ];
    let k: Vec<i32> = counts.iter().flat_map(|(v, n)| std::iter::repeat_n(*v, *n)).collect();
    assert_eq!((k.len(), k.iter().sum::<i32>(), k.iter().map(|v| v * v).sum::<i32>()), (51, -25, 563));
    let values: Vec<f64> = k.iter().map(|v| 5.0 + f64::from(*v) * 1e-3).collect();
    let o = Type1Options { tolerance: Some(0.1), resolution: Some(0.0005), ..Type1Options::default() };
    let r = type1(&values, 5.0, &o).unwrap();
    printed(r.mean, "4.99951", "Mean");
    printed(r.sd, "0.00332", "StDev");
    printed(r.study_var, "0.01991", "6*StDev (SV)");
    printed(r.bias, "-4.90196E-4", "Bias");
    // T without the sign of the bias, as on the page (|mean - reference|).
    printed(r.t, "1.05479", "T");
    printed_p(r.p, "0.29659", "P value");
    printed(r.cg.unwrap(), "1.00436", "Cg");
    printed(r.cgk.unwrap(), "0.95512", "Cgk");
    // The two percentages are printed with four decimals.
    near(r.pct_var_repeatability.unwrap(), 19.9132, 5e-5, "%Var (Repeatability)");
    near(r.pct_var_bias.unwrap(), 20.9397, 5e-5, "%Var (Repeatability and Bias)");
    // The resolution (not in the picture) is 0.5 % of the tolerance: good.
    assert_eq!(r.resolution, Some(Resolution::Good));
}

/// Linearity and %Linearity from a slope: 1.81818 % and a process variation of 0.083 give the printed 0.00151, 11.61316 %
/// and 23 the printed 2.67103.
#[test]
fn linearity_matches_the_printed_numbers() {
    for (pct_text, pv, lin_text) in [("1.81818", 0.083, "0.00151"), ("11.61316", 23.0, "2.67103")] {
        let (lin, pct) = linearity_terms(-pct_text.parse::<f64>().unwrap() / 100.0, pv);
        printed(lin, lin_text, "Linearity");
        printed(pct, pct_text, "%Linearity");
    }
}

/// d2 and d3 of the range by numerical integration reproduce the control chart table for m = 2 to 10 (its six decimals),
/// and the range constants beyond the table agree with scipy's quad (tools/gage-ref.py).
#[test]
fn range_constants_by_integration_match_the_table() {
    for m in 2..=10 {
        let (d2, d3) = integrated_range_moments(m);
        near(d2, qc::d2(m).unwrap(), 2e-6, &format!("d2({m}) by integration"));
        near(d3, qc::d3(m).unwrap(), 2e-6, &format!("d3({m}) by integration"));
    }
    // Beyond the table, against scipy's quad (the reference file).
    let reference = include_str!("../data/gage/reference.txt");
    let value = |key: &str| -> f64 {
        reference
            .lines()
            .find_map(|l| l.strip_prefix(key).map(|v| v.trim().parse::<f64>().unwrap()))
            .unwrap_or_else(|| panic!("no key {key}"))
    };
    for m in [12usize, 30] {
        let (d2, d3) = integrated_range_moments(m);
        // scipy's nested quad is good to about 1e-6 for d3 at m = 30 (halving the grid step here changes nothing beyond 1e-12).
        near(d2, value(&format!("range.d2.{m} ")), 2e-6, &format!("d2({m}) against quad"));
        near(d3, value(&format!("range.d3.{m} ")), 2e-6, &format!("d3({m}) against quad"));
    }
    let (d2, d3) = range_moments(200).unwrap();
    assert!(d2 > 5.4 && d2 < 5.6 && d3 > 0.5 && d3 < 0.6, "d2(200) = {d2}, d3(200) = {d3}");
}

/// d2* = sqrt(d2^2 + d3^2 / g): for one group of two values it is sqrt(2) exactly (the range of two normals has mean square 2),
/// and the printed AIAG values agree to two decimals (1.41, 1.28, 1.23 for m = 2; 1.91 and 1.81 for m = 3).
#[test]
fn d2_star_matches_the_printed_table_to_two_decimals() {
    near(d2_star(2, 1).unwrap(), 2f64.sqrt(), 1e-5, "d2*(2,1)");
    near(d2_star(3, 1).unwrap(), 1.91, 0.005, "d2*(3,1)");
    near(d2_star(2, 2).unwrap(), 1.28, 0.005, "d2*(2,2)");
    near(d2_star(2, 3).unwrap(), 1.23, 0.005, "d2*(2,3)");
    near(d2_star(3, 2).unwrap(), 1.81, 0.005, "d2*(3,2)");
}

/// The rows of a CSV of `part,ref,val` (or `part,operator,value`): the part and operator are numbered from 0.
fn csv_rows(text: &str) -> (Vec<usize>, Vec<f64>, Vec<f64>) {
    let (mut part, mut reference, mut val) = (Vec::new(), Vec::new(), Vec::new());
    for line in text.lines().skip(1).filter(|l| !l.trim().is_empty()) {
        let f: Vec<&str> = line.split(',').collect();
        part.push(f[0].parse::<usize>().unwrap() - 1);
        reference.push(f[1].parse().unwrap());
        val.push(f[2].parse().unwrap());
    }
    (part, reference, val)
}

/// The printed Gage Bias table: (reference, Bias, %Bias, T, P) per row, with "Average" last (the picture prints it first).
fn printed_bias(l: &Linearity, want: &[(f64, [&str; 4])], average: [&str; 4]) {
    assert_eq!(l.rows.len(), want.len());
    let rows = l.rows.iter().zip(want).map(|(got, (r, texts))| {
        assert_eq!(got.reference, *r);
        (got, *texts, format!("reference {r}"))
    });
    for (got, [bias, pct, t, p], what) in rows.chain([(&l.average, average, "Average".to_string())]) {
        printed(got.bias, bias, &format!("Bias of {what}"));
        printed(got.pct_bias.unwrap(), pct, &format!("%Bias of {what}"));
        printed(got.t, t, &format!("T of {what}"));
        printed_p(got.p, p, &format!("P of {what}"));
    }
}

/// The tutorial's report of the SD method (picture `t_880px-Gage_Linear_Bias_Analysis_05.png`, PV 0.083): one part per
/// reference value, 5 measurements each. The tutorial's data are not used: in each part four equal readings and one far
/// from them have the mean and the SD that follow from the printed bias and T; the report depends on nothing else. The
/// average follows with the standard error s / sqrt(all measurements) and 40 degrees of freedom; the formula on the page
/// for several parts would give T 0.31078.
#[test]
fn linearity_sd_bias_table_matches_the_printed_report() {
    let rows = [
        (24.5, ["-0.024", "28.91566", "-4.70679", "0.00926"]),
        (24.75, ["-0.006", "7.22892", "-1.1767", "0.30456"]),
        (25.0, ["-0.01", "12.04819", "-1.41421", "0.2302"]),
        (25.25, ["0.006", "7.22892", "1.1767", "0.30456"]),
        (25.5, ["0.01", "12.04819", "1.41421", "0.2302"]),
        (25.75, ["0.012", "14.45783", "1.80907", "0.1447"]),
        (26.0, ["0.02", "24.09639", "2.82843", "0.04742"]),
        (26.25, ["0.01", "12.04819", "1.41421", "0.2302"]),
        (26.5, ["0.024", "28.91566", "4.70679", "0.00926"]),
        (26.75, ["0.02", "24.09639", "2.82843", "0.04742"]),
    ];
    let (mut part, mut reference, mut val) = (Vec::new(), Vec::new(), Vec::new());
    for (i, (r, [bias, _, t, _])) in rows.iter().enumerate() {
        let (bias, t): (f64, f64) = (bias.parse().unwrap(), t.parse().unwrap());
        let sd = bias * 5f64.sqrt() / t;
        for shape in [2.0, -0.5, -0.5, -0.5, -0.5] {
            part.push(i);
            reference.push(*r);
            val.push(r + bias + sd * shape / 1.25f64.sqrt());
        }
    }
    let o = LinearityOptions { process_variation: Some(0.083), method: RepeatabilityMethod::SampleSd };
    let l = linearity(&part, &reference, &val, &o).unwrap();
    printed(l.intercept, "-0.45971", "Intercept");
    printed(l.intercept_se, "0.07234", "Intercept SE");
    printed(l.intercept_t, "-6.35458", "Intercept T");
    printed_p(l.intercept_p, "7.18726E-8", "Intercept P");
    printed(l.slope, "0.01818", "Slope");
    printed(l.slope_se, "0.00282", "Slope SE");
    printed(l.slope_t, "6.44281", "Slope T");
    printed_p(l.slope_p, "5.2634E-8", "Slope P");
    printed(l.s, "0.01433", "S");
    printed(l.r_squared, "0.46375", "R-Square");
    printed(l.linearity.unwrap(), "0.00151", "Linearity");
    printed(l.pct_linearity.unwrap(), "1.81818", "%Linearity");
    // The first fitted values of the data sheet (picture `..._04.png`).
    for (x, y) in [(24.5, "-0.01425"), (24.61842, "-0.0121"), (24.73684, "-0.00995"), (24.85526, "-0.0078")] {
        printed(l.intercept + l.slope * x, y, &format!("the line at {x}"));
    }
    printed_bias(&l, &rows, ["0.0062", "7.46988", "3.10778", "0.00346"]);
}

/// The tutorial's report of the sample range method (picture `LinearBiasGageGraph.png`, PV 23): seven references, one part
/// each, 6 measurements. The tutorial's data are not printed. The file is built from the printed numbers: in each part the
/// values are the mean and plus and minus R/2, c R and c R, where the mean follows from the printed bias and %Bias, the range R
/// from T, and the one number c from S. The regression, the averages and all p values are then results.
#[test]
fn linearity_range_bias_table_matches_the_printed_report() {
    let (part, reference, val) = csv_rows(include_str!("../data/gage/linearity_range_printed.csv"));
    let o = LinearityOptions { process_variation: Some(23.0), method: RepeatabilityMethod::SampleRange };
    let l = linearity(&part, &reference, &val, &o).unwrap();
    printed(l.intercept, "-0.9779", "Intercept");
    printed(l.intercept_se, "0.1123", "Intercept SE");
    printed(l.intercept_t, "-8.70828", "Intercept T");
    printed_p(l.intercept_p, "8.89909E-11", "Intercept P");
    printed(l.slope, "0.11613", "Slope");
    printed(l.slope_se, "0.01256", "Slope SE");
    printed(l.slope_t, "9.24981", "Slope T");
    printed_p(l.slope_p, "1.7419E-11", "Slope P");
    printed(l.s, "0.32546", "S");
    printed(l.r_squared, "0.68142", "R-Square");
    printed(l.linearity.unwrap(), "2.67103", "Linearity");
    printed(l.pct_linearity.unwrap(), "11.61316", "%Linearity");
    printed_bias(
        &l,
        &[
            (2.0, ["-0.86896", "3.7781", "-8.10983", "6.16636E-4"]),
            (4.0, ["-0.37293", "1.62143", "-3.26728", "0.02437"]),
            (6.0, ["-0.28125", "1.22283", "-2.42842", "0.06269"]),
            (8.0, ["-0.07188", "0.31252", "-0.57831", "0.58965"]),
            (10.0, ["0.28561", "1.24179", "2.18312", "0.08427"]),
            (12.0, ["0.31865", "1.38545", "3.1596", "0.02734"]),
            (14.0, ["0.64882", "2.82094", "4.40249", "0.00809"]),
        ],
        ["-0.04885", "0.21239", "-1.02892", "0.31135"],
    );
}

/// The degrees of freedom of the range method are those of AIAG's d2* table: 4.7 for 6 measurements in one part, and
/// 31.5 for 6 in each of 7 parts (the printed p values fit them).
#[test]
fn range_degrees_of_freedom_are_the_printed_ones() {
    near(range_df(6, 1).unwrap(), 4.7, 1e-9, "df of one part");
    near(range_df(6, 7).unwrap(), 31.5, 1e-9, "df of seven parts");
}

/// The nested study of the tutorial picture (`620px-NestedGageReport.png`): 3 operators, 10 parts each, 3 measurements.
/// The tutorial's data are not published; `nested_printed.csv` is built to the printed sums of squares (13.22549,
/// 52.68557, 25.97904), so the table and the ANOVA are checked against every printed number.
#[test]
fn nested_report_matches_the_printed_table() {
    let (part, _, val) = csv_rows(include_str!("../data/gage/nested_printed.csv"));
    let text = include_str!("../data/gage/nested_printed.csv");
    let op: Vec<usize> = text
        .lines()
        .skip(1)
        .filter(|l| !l.trim().is_empty())
        .map(|l| l.split(',').nth(1).unwrap().parse::<usize>().unwrap() - 1)
        .collect();
    let o = GageOptions { tolerance: None, ..GageOptions::default() };
    let n = nested_anova(&part, &op, &val, &o).unwrap();
    let a = &n.anova;
    // ANOVA with All Terms (df, SS, MS, F, P).
    let tested = [
        (&a.operator, 2.0, ["13.22549", "6.61275", "3.38886"], "0.04863", "Operator"),
        (&a.part, 27.0, ["52.68557", "1.95132", "4.50667"], "6.15391E-7", "Part(Operator)"),
    ];
    for (r, df, [ss, ms, f], p, what) in tested {
        assert_eq!(r.df, df, "DF of {what}");
        printed(r.ss, ss, &format!("SS of {what}"));
        printed(r.ms, ms, &format!("MS of {what}"));
        printed(r.f, f, &format!("F of {what}"));
        printed_p(r.p, p, &format!("P of {what}"));
    }
    assert_eq!((a.repeatability.df, a.total.df), (60.0, 89.0));
    printed(a.repeatability.ss, "25.97904", "SS of Repeatability");
    printed(a.repeatability.ms, "0.43298", "MS of Repeatability");
    printed(a.total.ss, "91.8901", "SS of Total");
    printed_table(
        &n.table.rows,
        &[
            ("Total Gage R&R", &["0.58836", "53.75768", "0.76705", "4.6023", "73.31963"]),
            ("Repeatability", &["0.43298", "39.56085", "0.65802", "3.94809", "62.89741"]),
            ("Reproducibility", &["0.15538", "14.19683", "0.39418", "2.3651", "37.67868"]),
            ("Operator", &["0.15538", "14.19683", "0.39418", "2.3651", "37.67868"]),
            ("Part-To-Part", &["0.50611", "46.24232", "0.71141", "4.26849", "68.00171"]),
            ("Part(Operator)", &["0.50611", "46.24232", "0.71141", "4.26849", "68.00171"]),
            ("Total Variation", &["1.09448", "100", "1.04617", "6.27703", "100"]),
        ],
    );
    assert_eq!(n.table.distinct_categories, Some(1));
}
