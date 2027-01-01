//! Runs `argos fit` on small files and checks what it prints and writes.

use std::path::{Path, PathBuf};
use std::process::Command;

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("argos-cli-fit-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// "noisy" in row i: a line with a fixed wiggle; "err" in row i: its error bar.
fn noisy(i: u32) -> f64 {
    1.5 + 0.5 * f64::from(i) + 0.3 * (7.0 * f64::from(i)).sin()
}
fn err(i: u32) -> f64 {
    0.1 + 0.2 * f64::from(i % 3)
}

/// x = 0..20; "line" is exactly 1.5 + 0.5x; "decay" is 3 + 7 exp(-x/4); "noisy" and its errors "err".
fn data_file(dir: &Path) -> PathBuf {
    let mut text = String::from("x,line,decay,noisy,err\nV,mA,mA,mA,mA\n");
    for i in 0..=20 {
        let x = f64::from(i);
        text.push_str(&format!("{x},{},{},{},{}\n", 1.5 + 0.5 * x, 3.0 + 7.0 * (-x / 4.0).exp(), noisy(i), err(i)));
    }
    let path = dir.join("data.csv");
    std::fs::write(&path, text).unwrap();
    path
}

/// EC50 marks on a dose-response fit figure (T398).
#[test]
fn a_dose_response_fit_marks_its_ec50_on_the_figure() {
    let dir = scratch("ec50");
    let data = dir.join("dr.csv");
    let mut text = String::from("logdose,response\n");
    for i in 0..21 {
        let x = -3.0 + 0.2 * f64::from(i);
        let y = 5.0 + 90.0 / (1.0 + 10f64.powf((-1.0 - x) * 1.2)) + 0.3 * (f64::from(i) * 1.7).sin();
        text.push_str(&format!("{x},{y}\n"));
    }
    std::fs::write(&data, text).unwrap();
    let d = data.to_str().unwrap();
    let figure = dir.join("dr.svg");
    let (ok, out, err) =
        argos(&["fit", d, "--y", "response", "--model", "DoseResp", "--plot", figure.to_str().unwrap(), "--mark-ec50"]);
    assert!(ok, "{err}");
    assert!(out.contains("EC50 marked at X = -0.99"), "{out}");
    let svg = std::fs::read_to_string(&figure).unwrap();
    assert!(svg.contains("<svg"), "a figure was written");
    // The vertical mark is labelled with the dose (T398), about 0.1 here, not with its log.
    let label = svg.split("EC50 = ").nth(1).and_then(|t| t.split('<').next()).unwrap_or("");
    assert!(label.starts_with("0.1"), "the label reads the dose: {label:?}");
    let (ok, _, err) = argos(&["fit", d, "--y", "response", "--plot", figure.to_str().unwrap(), "--mark-ec50"]);
    assert!(!ok && err.contains("has no EC50"), "a straight line has none: {err}");
    let (ok, _, err) = argos(&["fit", d, "--y", "response", "--mark-ec50"]);
    assert!(!ok && err.contains("--plot"), "{err}");
}

/// T398: two curves of a project on two different graphs. The figure of the first one shows only its own curve, so
/// only that curve is marked; the curve on the other graph is not on the figure and gets no mark.
#[test]
fn several_fits_mark_only_the_curves_on_the_figure() {
    use argos_core::template::Template;
    use argos_core::{ColumnData, Designation, Project};
    let dir = scratch("marks-figure");
    let (input, figure) = (dir.join("two.argos"), dir.join("two.svg"));
    let xs: Vec<f64> = (0..21).map(|i| -3.0 + 0.2 * f64::from(i)).collect();
    let curve = |logx0: f64| -> Vec<f64> {
        xs.iter()
            .enumerate()
            .map(|(i, x)| 5.0 + 90.0 / (1.0 + 10f64.powf((logx0 - x) * 1.2)) + 0.3 * (f64::from(i as u32) * 1.7).sin())
            .collect()
    };
    let mut p = Project::new();
    let b = p.add_workbook("");
    p.add_column(b, 0, Designation::X, ColumnData::numeric(xs.clone())).unwrap();
    let y1 = p.add_column(b, 0, Designation::Y, ColumnData::numeric(curve(-1.0))).unwrap();
    let y2 = p.add_column(b, 0, Designation::Y, ColumnData::numeric(curve(0.5))).unwrap();
    p.plot_columns(Template::Scatter, &[y1]).unwrap();
    p.plot_columns(Template::Scatter, &[y2]).unwrap();
    argos_io::project_file::save(&p, &input).unwrap();
    let (ok, out, err) = argos(&[
        "fit",
        input.to_str().unwrap(),
        "--y",
        "B,C",
        "--model",
        "DoseResp",
        "--plot",
        figure.to_str().unwrap(),
        "--mark-ec50",
    ]);
    assert!(ok, "{err}");
    assert_eq!(out.matches("EC50 marked at X = ").count(), 1, "only the curve on the figure is marked: {out}");
    assert!(out.contains("EC50 marked at X = -0.99"), "{out}");
    assert!(std::fs::read_to_string(&figure).unwrap().contains("<svg"), "the figure was written");

    // Both data sets on one graph: both fitted curves are on the figure, and each gets its own mark.
    let mut p = Project::new();
    let b = p.add_workbook("");
    p.add_column(b, 0, Designation::X, ColumnData::numeric(xs.clone())).unwrap();
    let y1 = p.add_column(b, 0, Designation::Y, ColumnData::numeric(curve(-1.0))).unwrap();
    let y2 = p.add_column(b, 0, Designation::Y, ColumnData::numeric(curve(0.5))).unwrap();
    p.plot_columns(Template::Scatter, &[y1, y2]).unwrap();
    let (input, figure) = (dir.join("one.argos"), dir.join("one.svg"));
    argos_io::project_file::save(&p, &input).unwrap();
    let (ok, out, err) = argos(&[
        "fit",
        input.to_str().unwrap(),
        "--y",
        "B,C",
        "--model",
        "DoseResp",
        "--plot",
        figure.to_str().unwrap(),
        "--mark-ec50",
    ]);
    assert!(ok, "{err}");
    let marks: Vec<f64> = out
        .lines()
        .filter_map(|l| l.strip_prefix("EC50 marked at X = ")?.split_whitespace().next()?.parse().ok())
        .collect();
    assert_eq!(marks.len(), 2, "both curves on the figure are marked: {out}");
    assert!((marks[0] + 1.0).abs() < 0.02 && (marks[1] - 0.5).abs() < 0.02, "{marks:?}");
    assert!(std::fs::read_to_string(&figure).unwrap().contains("<svg"), "the figure was written");
}

fn argos(args: &[&str]) -> (bool, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_argos")).args(args).output().expect("the program starts");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

/// The cells of the printed row that starts with `name`.
fn row<'a>(stdout: &'a str, name: &str) -> Vec<&'a str> {
    stdout
        .lines()
        .find(|l| l.split_whitespace().next() == Some(name))
        .unwrap_or_else(|| panic!("no row {name} in\n{stdout}"))
        .split_whitespace()
        .collect()
}

#[test]
fn a_linear_fit_prints_parameters_statistics_and_anova() {
    let dir = scratch("linear");
    let data = data_file(&dir);
    let export = dir.join("params.csv");
    let figure = dir.join("fit.svg");
    let project = dir.join("fit.argos");
    let (ok, stdout, stderr) = argos(&[
        "fit",
        data.to_str().unwrap(),
        "--y",
        "line",
        "--export",
        export.to_str().unwrap(),
        "--plot",
        figure.to_str().unwrap(),
        "--save",
        project.to_str().unwrap(),
    ]);
    assert!(ok, "stderr: {stderr}");
    assert_eq!(row(&stdout, "Intercept")[1], "1.5");
    assert_eq!(row(&stdout, "Slope")[1], "0.5");
    assert!(stdout.contains("Number of points"), "{stdout}");
    assert!(stdout.contains("Corrected Total"), "{stdout}");
    assert!(stdout.contains("FitLinear1"), "{stdout}");
    let params = std::fs::read_to_string(&export).unwrap();
    assert!(params.lines().any(|l| l.starts_with("Intercept,1.5")), "{params}");
    let svg = std::fs::read_to_string(&figure).unwrap();
    assert!(svg.contains("Linear fit"), "the legend names the fitted curve");
    assert!(project.exists());
}

#[test]
fn nonlinear_fits_take_starting_values_bounds_and_fixed_parameters() {
    let dir = scratch("nonlinear");
    let data = data_file(&dir);
    let d = data.to_str().unwrap();
    let (ok, stdout, stderr) = argos(&["fit", d, "--y", "decay", "--model", "ExpDec1"]);
    assert!(ok, "stderr: {stderr}");
    let t1: f64 = row(&stdout, "t1")[1].parse().unwrap();
    assert!((t1 - 4.0).abs() < 1e-5, "{stdout}");

    let (ok, stdout, stderr) = argos(&[
        "fit",
        d,
        "--y",
        "decay",
        "--formula",
        "y0 + A*exp(-x/t)",
        "--params",
        "y0,A,t",
        "--init",
        "A=5,t=2",
        "--fix",
        "y0=3",
        "--bounds",
        "t=0:",
    ]);
    assert!(ok, "stderr: {stderr}");
    assert_eq!(row(&stdout, "y0")[1], "3");
    assert!(row(&stdout, "y0").contains(&"fixed"));
    let t: f64 = row(&stdout, "t")[1].parse().unwrap();
    assert!((t - 4.0).abs() < 1e-5, "{stdout}");
}

#[test]
fn instrumental_weighting_uses_the_error_column_named_with_yerr() {
    let dir = scratch("weights");
    let data = data_file(&dir);
    let (ok, stdout, stderr) =
        argos(&["fit", data.to_str().unwrap(), "--y", "noisy", "--weight", "instrumental", "--yerr", "err"]);
    assert!(ok, "stderr: {stderr}");
    // Weighted least squares by hand, with w = 1/err^2.
    let (mut sw, mut sx, mut sy, mut sxx, mut sxy) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for i in 0..=20 {
        let (x, y, w) = (f64::from(i), noisy(i), 1.0 / (err(i) * err(i)));
        sw += w;
        sx += w * x;
        sy += w * y;
        sxx += w * x * x;
        sxy += w * x * y;
    }
    let slope = (sw * sxy - sx * sy) / (sw * sxx - sx * sx);
    let intercept = (sy - slope * sx) / sw;
    let printed = |name: &str| row(&stdout, name)[1].parse::<f64>().unwrap();
    assert!((printed("Slope") - slope).abs() < 1e-5 * slope.abs(), "{stdout}\nwant slope {slope}");
    assert!((printed("Intercept") - intercept).abs() < 1e-5 * intercept.abs().max(1.0), "{stdout}");
    // The unweighted fit gives a different slope, so the weights did something.
    let (_, plain, _) = argos(&["fit", data.to_str().unwrap(), "--y", "noisy"]);
    assert_ne!(row(&plain, "Slope")[1], row(&stdout, "Slope")[1]);

    // --yerr without instrumental weighting, and a count mismatch, are refused.
    let (ok, _, stderr) = argos(&["fit", data.to_str().unwrap(), "--y", "noisy", "--yerr", "err"]);
    assert!(!ok && stderr.contains("--weight instrumental"), "{stderr}");
    let (ok, _, stderr) =
        argos(&["fit", data.to_str().unwrap(), "--y", "noisy", "--weight", "instrumental", "--yerr", "err,line,decay"]);
    assert!(!ok && stderr.contains("one per --y column"), "{stderr}");
}

#[test]
fn the_function_list_and_clear_errors() {
    let (ok, stdout, _) = argos(&["fit", "--list"]);
    assert!(ok);
    assert!(stdout.lines().any(|l| l.trim_start().starts_with("Gauss ")), "{stdout}");

    let dir = scratch("errors");
    let data = data_file(&dir);
    let d = data.to_str().unwrap();
    for (args, expect) in [
        (vec!["fit", d, "--model", "NoSuchThing"], "--list"),
        (vec!["fit", d, "--model", "poly"], "poly:2"),
        (vec!["fit", d, "--y", "line", "--init", "Slope"], "NAME=VALUE"),
        (vec!["fit", d, "--y", "line", "--fix", "Nope=1"], "no parameter 'Nope'"),
        (vec!["fit", d, "--y", "line", "--weight", "instrumental"], "Y-error column"),
        (vec!["fit", d, "--confidence", "1.5"], "--confidence"),
    ] {
        let (ok, _, stderr) = argos(&args);
        assert!(!ok, "{args:?} should fail");
        assert!(stderr.contains(expect), "{args:?}: {stderr}");
    }
    let (ok, _, stderr) = argos(&["fit"]);
    assert!(!ok && stderr.contains("INPUT"), "{stderr}");
}

#[test]
fn a_second_fit_without_y_leaves_the_result_columns_of_the_first_alone() {
    let dir = scratch("refit");
    let data = dir.join("one.csv");
    let mut text = String::from(
        "x,y
",
    );
    for i in 0..=20 {
        let x = f64::from(i);
        text.push_str(&format!(
            "{x},{}
",
            3.0 + 7.0 * (-x / 4.0).exp()
        ));
    }
    std::fs::write(&data, text).unwrap();
    let project = dir.join("it.argos");
    let (ok, _, stderr) = argos(&["fit", data.to_str().unwrap(), "-m", "ExpDec1", "--save", project.to_str().unwrap()]);
    assert!(ok, "stderr: {stderr}");
    let (ok, stdout, stderr) = argos(&["fit", project.to_str().unwrap(), "-m", "linear"]);
    assert!(ok, "stderr: {stderr}");
    assert_eq!(
        stdout.matches("Number of points").count(),
        1,
        "one report set for one column:
{stdout}"
    );
    assert!(!stdout.contains("Fitted y"), "{stdout}");
}

#[test]
fn params_without_formula_is_refused() {
    let dir = scratch("params");
    let data = data_file(&dir);
    let (ok, _, stderr) = argos(&["fit", data.to_str().unwrap(), "-y", "line", "-m", "linear", "--params", "a,b"]);
    assert!(!ok);
    assert!(stderr.contains("--formula"), "{stderr}");
    let (ok, _, stderr) = argos(&["fit", data.to_str().unwrap(), "-y", "line", "--params", "a,b"]);
    assert!(!ok);
    assert!(stderr.contains("--formula"), "{stderr}");
}

#[test]
fn bands_are_listed_drawn_and_checked() {
    let dir = scratch("bands");
    let data = data_file(&dir);
    let d = data.to_str().unwrap();
    let figure = dir.join("bands.svg");
    let (ok, stdout, stderr) =
        argos(&["fit", d, "--y", "noisy", "--bands", "both", "--level", "90", "--plot", figure.to_str().unwrap()]);
    assert!(ok, "stderr: {stderr}");
    assert!(stdout.contains("Bands at 90% confidence level"), "{stdout}");
    assert!(stdout.contains("upper prediction limit") && stdout.contains("lower confidence limit"), "{stdout}");
    let svg = std::fs::read_to_string(&figure).unwrap();
    assert!(svg.contains("upper confidence limit"), "the bands are in the legend");

    let (ok, stdout, _) = argos(&["fit", d, "--y", "noisy", "--bands", "prediction"]);
    assert!(ok);
    assert!(stdout.contains("95%") && stdout.contains("prediction limit") && !stdout.contains("confidence limit"));
    let (ok, stdout, _) = argos(&["fit", d, "--y", "noisy"]);
    assert!(ok && !stdout.contains("Bands at"));

    for level in ["0", "100", "-5"] {
        let (ok, _, stderr) = argos(&["fit", d, "--bands", "both", &format!("--level={level}")]);
        assert!(!ok && stderr.contains("--level"), "{level}: {stderr}");
    }
}

#[test]
fn iteration_controls_are_passed_on_and_checked() {
    let dir = scratch("iterations");
    let data = data_file(&dir);
    let d = data.to_str().unwrap();
    let (ok, stdout, stderr) =
        argos(&["fit", d, "--y", "decay", "-m", "ExpDec1", "--max-iterations", "300", "--tolerance", "1e-12"]);
    assert!(ok, "stderr: {stderr}");
    let t1: f64 = row(&stdout, "t1")[1].parse().unwrap();
    assert!((t1 - 4.0).abs() < 1e-5, "{stdout}");
    let (ok, _, stderr) = argos(&["fit", d, "--y", "decay", "-m", "ExpDec1", "--max-iterations", "0"]);
    assert!(!ok && stderr.contains("--max-iterations"), "{stderr}");
    let (ok, _, stderr) = argos(&["fit", d, "--y", "decay", "-m", "ExpDec1", "--tolerance", "0"]);
    assert!(!ok && stderr.contains("--tolerance"), "{stderr}");
}

#[test]
fn linear_fit_with_x_error_takes_the_x_error_column() {
    let dir = scratch("xerr");
    let mut text = String::from("x,y,sx\n");
    for i in 0..=10 {
        let x = f64::from(i);
        text.push_str(&format!("{x},{},0.1\n", 1.0 + 2.0 * x + 0.2 * (3.0 * x).sin()));
    }
    let path = dir.join("xe.csv");
    std::fs::write(&path, text).unwrap();
    let (ok, out, err) = argos(&["fit", path.to_str().unwrap(), "--model", "linearx", "--y", "B", "--xerr", "C"]);
    assert!(ok, "{err}");
    assert!(out.contains("Slope"), "{out}");
    let (ok, _, err) = argos(&["fit", path.to_str().unwrap(), "--model", "linearx", "--y", "B"]);
    assert!(!ok);
    assert!(err.contains("X-error"), "{err}");
}

/// The data of T832 (x = 1..8 with the errors of the brief). The numbers are from mpmath (the brief's
/// table), not from this program: York (with and without the correlation 0.5), FV and Deming.
#[test]
fn linear_fit_with_x_error_takes_the_computation_method() {
    let dir = scratch("xerr-methods");
    let text = "x,y,sx,sy\n1,2.3,0.1,0.2\n2,3.9,0.2,0.3\n3,6.4,0.15,0.25\n4,7.7,0.3,0.4\n5,10.6,0.25,0.3\n6,11.5,0.2,0.2\n7,14.4,0.1,0.45\n8,15.8,0.35,0.3\n";
    let path = dir.join("d1.csv");
    std::fs::write(&path, text).unwrap();
    let p = path.to_str().unwrap();
    let york = ["fit", p, "--model", "linearx", "--y", "y", "--xerr", "sx", "--weight", "instrumental", "--yerr", "sy"];
    let run = |more: &[&str]| argos(&[&york[..], more].concat());
    let (ok, out, err) = run(&[]);
    assert!(ok, "{err}");
    for part in ["0.291932", "1.96002", "0.286031", "0.0685141", "0.69662"] {
        assert!(out.contains(part), "York {part} missing in {out}");
    }
    let (ok, out, err) = run(&["--xy-corr", "0.5"]);
    assert!(ok, "{err}");
    for part in ["0.293527", "1.96043", "0.227567", "0.0573621", "1.22188"] {
        assert!(out.contains(part), "York r=0.5 {part} missing in {out}");
    }
    let (ok, out, err) = run(&["--xerr-method", "fv"]);
    assert!(ok, "{err}");
    for part in ["0.291932", "1.96002", "0.237969", "0.0566378"] {
        assert!(out.contains(part), "FV {part} missing in {out}");
    }
    // Deming needs no error column. The numbers are the brief's mpmath values for SDx = SDy = 1 (not from Origin).
    let deming = ["fit", p, "--model", "linearx", "--y", "y", "--xerr-method", "deming"];
    let (ok, out, err) = argos(&deming);
    assert!(ok, "{err}");
    for part in ["0.178705", "1.97695", "0.33044", "0.0654862", "0.036427"] {
        assert!(out.contains(part), "Deming {part} missing in {out}");
    }
    let (ok, out, err) = argos(&[&deming[..], &["--sd-y", "2"]].concat());
    assert!(ok, "{err}");
    for part in ["0.196341", "1.97304", "0.329908", "0.0653752", "0.022595"] {
        assert!(out.contains(part), "Deming SDy=2 {part} missing in {out}");
    }
    // What the method does not take is refused.
    let (ok, _, err) = argos(&[&york[..], &["--xerr-method", "fv", "--xy-corr", "0.5"]].concat());
    assert!(!ok && err.contains("--xy-corr"), "{err}");
    let (ok, _, err) = argos(&[&york[..], &["--sd-x", "2", "--xerr-method", "fv"]].concat());
    assert!(!ok && err.contains("--sd-x"), "{err}");
    let (ok, _, err) = argos(&["fit", p, "--model", "linear", "--y", "y", "--xerr-method", "deming"]);
    assert!(!ok && err.contains("--model linearx"), "{err}");
    let (ok, _, err) = argos(&[&york[..], &["--xerr-method", "newton"]].concat());
    assert!(!ok && err.contains("york, fv or deming"), "{err}");
}

#[test]
fn orthogonal_distance_regression_takes_both_error_columns() {
    let dir = scratch("odr");
    let mut text = String::from("x,y,sy,sx\n");
    for i in 0..=20 {
        let x = 0.5 * f64::from(i);
        let y = 1.0 + 8.0 * (-(x + 0.1 * (3.0 * x).sin()) / 1.5).exp() + 0.05 * (7.0 * x).cos();
        text.push_str(&format!("{x},{y},0.05,0.1\n"));
    }
    let path = dir.join("odr.csv");
    std::fs::write(&path, text).unwrap();
    let p = path.to_str().unwrap();
    let base = ["fit", p, "--y", "y", "--model", "ExpDec1"];
    let with = |more: &[&str]| argos(&[&base[..], more].concat());
    let (ok, out, err) = with(&["--algorithm", "odr", "--xerr", "sx", "--weight", "instrumental", "--yerr", "sy"]);
    assert!(ok, "{err}");
    // scipy.odr 1.17 for the same points: y0 1.000223, A1 7.92551, t1 1.506633, res_var 0.6149945.
    for part in ["ExpDec1 (ODR)", "1.00022", "7.9255", "1.50663", "0.614995"] {
        assert!(out.contains(part), "{part} missing in {out}");
    }
    // Without the algorithm, the X errors would be ignored: refused. So are the fits that cannot use them.
    for (more, why) in [
        (&["--xerr", "sx"][..], "--algorithm odr"),
        (&["--algorithm", "odr", "--rout", "1"], "ROUT does not work"),
        (&["--algorithm", "odr", "--global", "--y", "sy"], "at a time"),
    ] {
        let (ok, _, err) = with(more);
        assert!(!ok && err.contains(why), "{err}");
    }
    let (ok, _, err) = argos(&["fit", p, "--y", "y", "--algorithm", "odr"]);
    assert!(!ok && err.contains("--model linearx"), "{err}");
    let (ok, out, err) =
        argos(&["fit", p, "--y", "y", "--algorithm", "odr", "--xerr", "sx", "--rank", "ExpDec1,ExpDec2,Gauss"]);
    assert!(ok && out.contains("Rank") && out.contains("ExpDec2"), "{out}{err}");
    // A bell on a decay has no best fit: it is listed as failed, not ranked.
    assert!(err.contains("Gauss was skipped"), "{err}");
}

#[test]
fn regress_compare_and_rank_print_their_tables() {
    let dir = scratch("more");
    let data = data_file(&dir);
    let p = data.to_str().unwrap();
    let (ok, out, err) = argos(&["fit", p, "--y", "noisy", "--regress", "x,decay"]);
    assert!(ok, "{err}");
    assert!(out.contains("Intercept") && out.contains("Prob>F"), "{out}");
    // An exact exponential can fit to a residual of exactly 0 (it does on macOS on arm64), which
    // leaves AIC undefined; a little fixed noise keeps the comparison meaningful on every machine.
    let mut text = String::from("x,decay\n");
    for i in 0..=20 {
        let x = f64::from(i);
        text.push_str(&format!("{x},{}\n", 3.0 + 7.0 * (-x / 4.0).exp() + 0.01 * (3.0 * x).sin()));
    }
    let noisy_decay = dir.join("decay.csv");
    std::fs::write(&noisy_decay, text).unwrap();
    let q = noisy_decay.to_str().unwrap();
    let (ok, out, err) = argos(&["fit", q, "--y", "decay", "--model", "ExpDec1", "--compare", "linear"]);
    assert!(ok, "{err}");
    assert!(out.contains("AIC:    ExpDec1 is preferred"), "{out}");
    let (ok, out, err) = argos(&["fit", p, "--y", "decay", "--rank", "ExpDec1,Gauss,ExpDec2"]);
    assert!(ok, "{err}");
    assert!(out.contains("Rank") && out.contains("ExpDec1"), "{out}");
}

/// An XYZ file on an 11 x 11 grid: columns x, y and z = 2 + 0.5 x - 0.25 y + 0.4 x*y (exact).
fn xyz_file(dir: &Path) -> PathBuf {
    let mut text = String::from("x,y,z\n");
    for i in 0..121 {
        let (x, y) = (f64::from(i % 11) * 0.5, f64::from(i / 11) * 0.5);
        text.push_str(&format!(
            "{x},{y},{}\n",
            2.0 + 0.5 * x - 0.25 * y + 0.4 * x * y + 0.02 * (13.0 * f64::from(i)).sin()
        ));
    }
    let path = dir.join("xyz.csv");
    std::fs::write(&path, text).unwrap();
    path
}

#[test]
fn a_surface_fit_takes_z_and_a_surface_function() {
    let dir = scratch("surface");
    let data = xyz_file(&dir);
    let d = data.to_str().unwrap();
    let project = dir.join("surface.argos");
    // The file's columns are X, Y, Y: name the independent Y column and the Z column.
    let (ok, stdout, stderr) =
        argos(&["fit", d, "--z", "z", "--y", "y", "--model", "Poly2D", "--save", project.to_str().unwrap()]);
    assert!(ok, "stderr: {stderr}");
    let value = |name: &str| -> f64 { row(&stdout, name)[1].parse().unwrap() };
    assert!((value("z0") - 2.0).abs() < 0.05, "{stdout}");
    assert!((value("a") - 0.5).abs() < 0.05, "{stdout}");
    assert!((value("f") - 0.4).abs() < 0.05, "{stdout}");
    assert!(stdout.contains("FitSurface1") && stdout.contains("Corrected Total"), "{stdout}");
    assert!(project.exists());

    // The list names the surface category; a curve function or a plot request is refused.
    let (ok, list, _) = argos(&["fit", "--list"]);
    assert!(ok);
    assert!(list.contains("Surface Fitting") && list.contains("Gauss2D"), "{list}");
    let (ok, _, stderr) = argos(&["fit", d, "--z", "z", "--y", "y", "--model", "Gauss"]);
    assert!(!ok && stderr.contains("surface function"), "{stderr}");
    let (ok, _, stderr) = argos(&["fit", d, "--z", "z", "--y", "y", "--model", "Plane", "--plot", "x.png"]);
    assert!(!ok && stderr.contains("--plot"), "{stderr}");
    let (ok, _, stderr) = argos(&["fit", d, "--x", "x", "--y", "z"]);
    assert!(!ok && stderr.contains("--z"), "{stderr}");
}

#[test]
fn covariance_and_correlation_matrices_go_to_the_parameter_sheet() {
    let dir = scratch("matrices");
    let data = data_file(&dir);
    let export = dir.join("params.csv");
    let (ok, _, stderr) = argos(&[
        "fit",
        data.to_str().unwrap(),
        "--y",
        "noisy",
        "--covariance",
        "--correlation",
        "--export",
        export.to_str().unwrap(),
    ]);
    assert!(ok, "stderr: {stderr}");
    let params = std::fs::read_to_string(&export).unwrap();
    let header = params.lines().next().unwrap();
    assert!(header.ends_with("Intercept,Slope,Intercept,Slope"), "{params}");
    let cells = |name: &str| -> Vec<f64> {
        let line = params.lines().find(|l| l.starts_with(&format!("{name},"))).unwrap();
        line.split(',').rev().take(4).map(|c| c.parse().unwrap()).collect::<Vec<f64>>().into_iter().rev().collect()
    };
    let (i, s) = (cells("Intercept"), cells("Slope"));
    assert_eq!((i[2], s[3]), (1.0, 1.0), "{params}");
    assert!(
        (i[1] - s[0]).abs() < 1e-15 && i[3] < 0.0 && (i[3] - i[1] / (i[0] * s[1]).sqrt()).abs() < 1e-12,
        "{params}"
    );
}

/// `--no-auto-init` (T331): the fit starts from 1 (or --param) instead of the guess and still converges.
#[test]
fn auto_parameter_initialization_can_be_turned_off() {
    let dir = scratch("no-auto-init");
    let data = data_file(&dir);
    let d = data.to_str().unwrap();
    let (ok, stdout, stderr) = argos(&["fit", d, "--y", "decay", "-m", "ExpDec1", "--no-auto-init"]);
    assert!(ok, "stderr: {stderr}");
    let t1: f64 = row(&stdout, "t1")[1].parse().unwrap();
    assert!((t1 - 4.0).abs() < 1e-4, "{stdout}");
    let (ok, _, stderr) =
        argos(&["fit", d, "--y", "decay", "-m", "ExpDec1", "--no-auto-init", "--max-iterations", "1"]);
    assert!(ok || stderr.contains("iteration"), "{stderr}");
}

/// `--rout Q` (T535): a robust fit finds a planted outlier and the fit leaves it out.
#[test]
fn rout_leaves_an_outlier_out_of_the_fit() {
    let dir = scratch("rout");
    let path = dir.join("rout.csv");
    let mut text = String::from(
        "x,y
",
    );
    for i in 0..30 {
        let x = f64::from(i) * 0.5;
        let y = 2.0 + 3.0 * (-x / 4.0).exp() + 0.01 * (5.0 * x).sin() + if i == 9 { 1.5 } else { 0.0 };
        text.push_str(&format!(
            "{x},{y}
"
        ));
    }
    std::fs::write(&path, text).unwrap();
    let d = path.to_str().unwrap();
    let (ok, stdout, stderr) = argos(&["fit", d, "--y", "y", "-m", "ExpDec1", "--rout", "1"]);
    assert!(ok, "stderr: {stderr}");
    // The ROUT note is one of the fit's warnings, printed on stderr.
    let all = format!("{stdout}{stderr}");
    assert!(all.contains("1 outlier(s)") && all.contains("point(s) 10"), "{all}");
    let (ok, _, stderr) = argos(&["fit", d, "--y", "y", "-m", "Linear", "--rout", "1"]);
    assert!(!ok && stderr.contains("ROUT"), "{stderr}");
    // --mask-outliers (T535): the outlier's Y cell (row 10, counted from 0 as the project keeps it) is masked in the
    // saved project; without the option no cell is masked; without --rout the option is refused.
    let masked_rows = |file: &std::path::Path| -> Vec<usize> {
        let p = argos_io::project_file::load(file).unwrap();
        let sheet = &p.workbooks().next().unwrap().sheets[0];
        sheet.column_by_name("y").unwrap().mask.iter().copied().collect()
    };
    let saved = dir.join("masked.argos");
    let (ok, _, stderr) = argos(&[
        "fit",
        d,
        "--y",
        "y",
        "-m",
        "ExpDec1",
        "--rout",
        "1",
        "--mask-outliers",
        "--save",
        saved.to_str().unwrap(),
    ]);
    assert!(ok, "stderr: {stderr}");
    assert_eq!(masked_rows(&saved), vec![9]);
    let plain = dir.join("plain.argos");
    let (ok, _, stderr) =
        argos(&["fit", d, "--y", "y", "-m", "ExpDec1", "--rout", "1", "--save", plain.to_str().unwrap()]);
    assert!(ok, "stderr: {stderr}");
    assert!(masked_rows(&plain).is_empty());
    let (ok, _, stderr) = argos(&["fit", d, "--y", "y", "-m", "ExpDec1", "--mask-outliers"]);
    assert!(!ok && stderr.contains("rout"), "{stderr}");
}

/// `--mask-outliers` on a saved project (T535): the mask is followed as an edit in the window is, so a formula that
/// reads the masked Y column is recalculated and its cell in the outlier row is missing in the saved project.
#[test]
fn a_mask_from_the_command_line_is_followed_by_formulas() {
    use argos_core::{ColumnData, Designation, Project, RecalcMode};
    let dir = scratch("mask-follows");
    let (input, output) = (dir.join("in.argos"), dir.join("out.argos"));
    let xs: Vec<f64> = (0..30).map(|i| f64::from(i) * 0.5).collect();
    let ys: Vec<f64> = xs
        .iter()
        .enumerate()
        .map(|(i, x)| 2.0 + 3.0 * (-x / 4.0).exp() + 0.01 * (5.0 * x).sin() + if i == 9 { 1.5 } else { 0.0 })
        .collect();
    let mut p = Project::new();
    let b = p.add_workbook("");
    p.add_column(b, 0, Designation::X, ColumnData::numeric(xs)).unwrap();
    p.add_column(b, 0, Designation::Y, ColumnData::numeric(ys)).unwrap();
    let twice = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![])).unwrap();
    p.set_column_values_with(twice, "[Book1]Sheet1!col(B)*2", None, RecalcMode::Auto).unwrap();
    argos_io::project_file::save(&p, &input).unwrap();
    let (ok, _, stderr) = argos(&[
        "fit",
        input.to_str().unwrap(),
        "--y",
        "B",
        "-m",
        "ExpDec1",
        "--rout",
        "1",
        "--mask-outliers",
        "--save",
        output.to_str().unwrap(),
    ]);
    assert!(ok, "stderr: {stderr}");
    let saved = argos_io::project_file::load(&output).unwrap();
    let sheet = &saved.workbooks().next().unwrap().sheets[0];
    let masked: Vec<usize> = sheet.column_by_name("B").unwrap().mask.iter().copied().collect();
    assert_eq!(masked, vec![9]);
    // The fit adds its own columns to the sheet, so the formula column is found by its formula.
    let calc = sheet.columns.iter().find(|c| c.formula.as_deref() == Some("[Book1]Sheet1!col(B)*2")).unwrap();
    let doubled = calc.numeric().unwrap();
    assert!(doubled[9].is_nan(), "the formula reads the masked cell as missing: {doubled:?}");
    assert!(doubled[8].is_finite() && doubled[10].is_finite(), "{doubled:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// `fit --regress ... --best-subsets` (T347): the table of every subset with the preferred ones.
#[test]
fn best_subsets_ranks_every_subset_of_the_regressors() {
    let dir = scratch("best-subsets");
    let mut text = String::from("a,b,c,y\n");
    for i in 0..30 {
        let (a, b, c) = (f64::from(i) / 3.0, (f64::from(i) * 1.7).sin(), (f64::from(i) * 0.4).cos() * 2.0);
        text.push_str(&format!("{a},{b},{c},{}\n", 3.0 + 1.5 * a + 0.8 * c + 0.02 * (f64::from(i) * 5.1).sin()));
    }
    let data = dir.join("mr.csv");
    std::fs::write(&data, text).unwrap();
    let (ok, stdout, stderr) =
        argos(&["fit", data.to_str().unwrap(), "--y", "y", "--regress", "a,b,c", "--best-subsets"]);
    assert!(ok, "stderr: {stderr}");
    assert!(stdout.contains("Adj. R^2") && stdout.contains("BestSubsets"), "{stdout}");
    let line =
        stdout.lines().find(|l| l.contains("BIC") && l.starts_with('a') && l.contains(", c")).unwrap_or_default();
    assert!(!line.is_empty(), "the a, c subset is marked best by BIC: {stdout}");
    let (ok, _, stderr) = argos(&["fit", data.to_str().unwrap(), "--y", "y", "--best-subsets"]);
    assert!(!ok && stderr.contains("regress"), "{stderr}");
}

/// `--force` and `--max-predictors` (T347): only the subsets with b and at most two predictors are fitted.
#[test]
fn best_subsets_can_force_a_predictor_and_limit_the_size() {
    let dir = scratch("best-subsets-force");
    let mut text = String::from("a,b,c,y\n");
    for i in 0..30 {
        let (a, b, c) = (f64::from(i) / 3.0, (f64::from(i) * 1.7).sin(), (f64::from(i) * 0.4).cos() * 2.0);
        text.push_str(&format!("{a},{b},{c},{}\n", 3.0 + 1.5 * a + 0.8 * c + 0.02 * (f64::from(i) * 5.1).sin()));
    }
    let data = dir.join("mr.csv");
    std::fs::write(&data, text).unwrap();
    let d = data.to_str().unwrap();
    let (ok, stdout, stderr) =
        argos(&["fit", d, "--y", "y", "--regress", "a,b,c", "--best-subsets", "--force", "b", "--max-predictors", "2"]);
    assert!(ok, "stderr: {stderr}");
    let rows: Vec<&str> =
        stdout.lines().filter(|l| l.starts_with('a') || l.starts_with('b') || l.starts_with('c')).collect();
    assert_eq!(rows.len(), 3, "{stdout}");
    assert!(rows.iter().all(|l| l.contains('b')), "{stdout}");
    // Regression without --best-subsets: the refusal must come from --force's and --max-predictors' own requirement.
    let (ok, _, stderr) = argos(&["fit", d, "--y", "y", "--regress", "a,b", "--force", "b"]);
    assert!(!ok && stderr.contains("--best-subsets"), "{stderr}");
    let (ok, _, stderr) = argos(&["fit", d, "--y", "y", "--regress", "a,b", "--max-predictors", "2"]);
    assert!(!ok && stderr.contains("--best-subsets"), "{stderr}");
    let (ok, _, stderr) = argos(&["fit", d, "--y", "y", "--regress", "a,b", "--best-subsets", "--force", "c"]);
    assert!(!ok && stderr.contains("--force c is not one of the --regress columns"), "{stderr}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Find X from Y and Find Y from X (T779): printed, and written to sheets that keep working.
#[test]
fn find_x_and_find_y_print_the_values_of_the_standard_curve_with_limits() {
    let dir = scratch("find-xy");
    let data = dir.join("standard.csv");
    let y = [0.02, 0.115, 0.198, 0.312, 0.401, 0.489, 0.618, 0.795, 1.012, 1.19];
    let x = [0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 8.0, 10.0, 12.0];
    let mut text = String::from("conc,signal\n");
    for (x, y) in x.iter().zip(&y) {
        text.push_str(&format!("{x},{y}\n"));
    }
    std::fs::write(&data, text).unwrap();
    let d = data.to_str().unwrap();
    let project = dir.join("standard.argos");
    let save = project.to_str().unwrap();
    let (ok, out, err) = argos(&["fit", d, "--find-x", "0.5,1.5", "--find-y", "-3,2.5", "--find-ci", "--save", save]);
    assert!(ok, "{err}");
    // The numbers are those of crates/core/tests/it/find_xy.rs (statsmodels).
    let after = out.split("Sheet FitLinearFindXfromY1:").nth(1).unwrap_or_else(|| panic!("{out}"));
    assert_eq!(&row(after, "0.5")[1..], ["4.94791", "4.67711", "5.2187"], "{out}");
    assert_eq!(&row(after, "1.5")[1..], ["15.0873", "14.9468", "15.2279"], "{out}");
    let after = out.split("Sheet FitLinearFindYfromX1:").nth(1).unwrap();
    assert_eq!(&row(after, "2.5")[1..], ["0.258575", "0.248758", "0.268393"], "{out}");
    let p = argos_io::project_file::load(&project).unwrap();
    assert_eq!(p.analysis_links.len(), 2);
    // Up to two solutions of a parabola; a Y beyond the data has none.
    let (ok, out, err) = argos(&["fit", d, "--model", "poly:2", "--find-x", "0.5,9", "--find-x-columns", "2"]);
    assert!(ok, "{err}");
    let after = out.split("Sheet FitPolynomialFindXfromY1:").nth(1).unwrap();
    assert!(after.contains("X Value 2"), "{out}");
    assert_eq!(row(after, "9")[1..], ["--", "--"], "{out}");
    for (args, why) in [
        (vec!["--find-ci"], "--find-x"),
        (vec!["--find-x", "1", "--rank", "ExpDec1,Line"], "--rank"),
        (vec!["--find-x", "1", "--find-x-columns", "0"], "between 1 and 20"),
    ] {
        let mut all = vec!["fit", d];
        all.extend(args);
        let (ok, _, err) = argos(&all);
        assert!(!ok && err.contains(why), "{all:?}: {err}");
    }
}

/// The functions of the published reference (T780): listed with their parameters, fitted with the inhibitor
/// concentration held, saved and read back.
#[test]
fn a_tight_binding_inhibition_is_fitted_with_the_known_concentrations_held() {
    let (ok, list, _) = argos(&["fit", "--list"]);
    assert!(ok);
    for (name, params) in [
        ("DoseResp5P", "A1, A2, LogEC50, p, s"),
        ("OneSiteCompFitKi", "A1, A2, logKi, H1, H2"),
        ("Nonessencial2", "Vmax, Km, Ka, alpha, beta, S"),
        ("SquareWaveMod", "a, b, x0, duty, T"),
        ("FraserSuzuki", "y0, xc, A, w, a3"),
    ] {
        let line = list.lines().find(|l| l.split_whitespace().next() == Some(name));
        assert!(line.is_some_and(|l| l.ends_with(&format!("  {params}"))), "{name}: {line:?}");
    }
    let dir = scratch("tight-binding");
    let data = dir.join("inhibition.csv");
    let (vmax, km, ki, e, s) = (100.0, 5.0, 2.0, 1.0, 3.0);
    let mut text = String::from("I,rate\n");
    for i in 0..41 {
        let x = 0.5 * f64::from(i);
        let kap = ki * (s / km + 1.0);
        let b: f64 = e - x - kap;
        let y = vmax * s / (km + s) / (2.0 * e) * (b + (b * b + 4.0 * e * kap).sqrt());
        text.push_str(&format!("{x},{}\n", y + 0.02 * (37.0 * f64::from(i)).sin()));
    }
    std::fs::write(&data, text).unwrap();
    let project = dir.join("inhibition.argos");
    let (ok, out, err) = argos(&[
        "fit",
        data.to_str().unwrap(),
        "--model",
        "competitiveinhibition",
        "--init",
        "Vmax=60",
        "--fix",
        "Km=5",
        "--fix",
        "E=1",
        "--fix",
        "S=3",
        "--save",
        project.to_str().unwrap(),
    ]);
    assert!(ok, "{err}");
    let value = |name: &str| -> f64 { row(&out, name)[1].parse().unwrap() };
    assert!((value("Vmax") - 100.0).abs() < 0.5 && (value("Ki") - 2.0).abs() < 0.03, "{out}");
    assert!(out.contains("Kap = Ki*(S/Km + 1)"), "the equation is printed: {out}");
    let p = argos_io::project_file::load(&project).unwrap();
    assert!(p.workbooks().next().unwrap().sheets.len() > 1);
}

/// The residual analysis (T799): printed, written to columns and sheets, and drawn.
#[test]
fn the_residual_analysis_is_printed_drawn_and_saved() {
    let dir = scratch("fit-residuals");
    let data = dir.join("runs.csv");
    // The data of tools/fit-residuals-ref.py.
    let x = [1.0, 1.0, 2.0, 2.0, 2.0, 3.5, 3.5, 5.0, 5.0, 6.25, 7.0, 8.0];
    let y = [2.31, 2.02, 2.95, 3.3, 3.11, 4.6, 5.9, 5.52, 5.21, 6.6, 6.93, 9.4];
    let z = [0.3, 1.9, -0.7, 2.2, 0.4, 1.1, -1.3, 0.8, 2.6, -0.2, 1.5, 0.1];
    let mut text = String::from("dose,signal,age\n");
    for ((x, y), z) in x.iter().zip(&y).zip(&z) {
        text.push_str(&format!("{x},{y},{z}\n"));
    }
    std::fs::write(&data, text).unwrap();
    let d = data.to_str().unwrap();
    let (project, figure) = (dir.join("runs.argos"), dir.join("residuals.svg"));
    let (save, draw) = (project.to_str().unwrap(), figure.to_str().unwrap());
    let all = ["--residuals", "standardized,studentized,deleted,leverage,cook,atkinson", "--outliers", "--lack-of-fit"];
    let plots = ["--more-statistics", "--residual-plots", "all", "--residual-type", "studentized"];
    let mut args = vec!["fit", d, "--y", "signal"];
    args.extend(all);
    args.extend(plots);
    args.extend(["--residual-figure", draw, "--save", save]);
    let (ok, out, err) = argos(&args);
    assert!(ok, "{err}");
    // statsmodels: residuals_ref.json.
    assert_eq!(row(&out, "Lack")[3..], ["5", "2.9877", "0.59754", "2.99819", "0.12671"], "{out}");
    assert_eq!(row(&out, "Pure")[2..], ["5", "0.9965", "0.1993"], "{out}");
    let after = out.split("Outliers (studentized residual beyond 2):").nth(1).unwrap_or_else(|| panic!("{out}"));
    assert_eq!(row(after, "7")[..3], ["7", "3.5", "5.9"], "{out}");
    assert!(out.contains("Root-MSE (SD)") && out.contains("Studentized Deleted Residual of signal"), "{out}");
    assert!(std::fs::read_to_string(&figure).unwrap().contains("<svg"));
    let p = argos_io::project_file::load(&project).unwrap();
    let book = p.workbooks().next().unwrap();
    let names: Vec<&str> = book.sheets.iter().map(|s| s.name.as_str()).collect();
    assert!(names.contains(&"FitOutliers1") && names.contains(&"FitResidual1"), "{names:?}");
    assert_eq!(p.graphs().next().unwrap().layers.len(), 6);

    let mut args = vec!["fit", d, "--y", "signal", "--regress", "dose,age", "--lack-of-fit", "--outliers"];
    args.extend(["--residual-plots", "independent,normal", "--separate-residual-plots"]);
    let (ok, out, err) = argos(&args);
    assert!(ok && err.contains("no combination of X values occurs more than once"), "{out}{err}");
    // With the age in the model no studentized residual is beyond 2 (statsmodels: 1.83 at most).
    assert!(out.contains("No outliers") && out.contains("Graph2: Residual vs. Independents Plot (age), "), "{out}");
    assert!(out.contains("Graph3: Normal Probability Plot of Residuals"), "{out}");
    // Only the chosen rows: 2 to 9 of 12.
    let (ok, out, err) = argos(&["fit", d, "--y", "signal", "--regress", "dose,age", "--rows", "2:9", "--outliers"]);
    assert!(ok && row(&out, "Number")[3] == "8", "{out}{err}");
    // Two points leave no degrees of freedom: that is no finding about outliers.
    let (ok, out, err) = argos(&["fit", d, "--y", "signal", "--rows", "2:3", "--outliers"]);
    assert!(ok && err.contains("residuals are not defined") && !out.contains("utliers"), "{out}{err}");
    for (args, why) in [
        (vec!["--regress", "dose,age", "--x-range", "1:3"], "--rows"),
        (vec!["--residual-type", "deleted"], "--residual-plots"),
        (vec!["--outliers", "--rank", "Line,ExpDec1"], "--rank"),
        (vec!["--residual-figure", "a.png"], "--residual-plots"),
        (vec!["--residuals", "best"], "standardized"),
    ] {
        let mut all = vec!["fit", d];
        all.extend(args);
        let (ok, _, err) = argos(&all);
        assert!(!ok && err.contains(why), "{all:?}: {err}");
    }
}

/// Concatenate Fit (T836): two Y columns joined into one data set and fitted once. Example 1 of the brief:
/// the joined line is intercept 0.27, slope 1.94 (statsmodels on the ten stacked points; not Origin output).
#[test]
fn concatenate_fits_the_joined_columns_once_and_refuses_the_modes_it_cannot_use() {
    let dir = scratch("concat");
    let data = dir.join("two.csv");
    std::fs::write(&data, "x,y1,y2\nV,V,V\n1,2.1,2.4\n2,3.9,4.3\n3,6.2,5.9\n4,7.8,8.4\n5,10.1,9.8\n").unwrap();
    let d = data.to_str().unwrap();
    let (ok, out, err) = argos(&["fit", d, "--y", "y1,y2", "--concatenate"]);
    assert!(ok, "{err}");
    assert!(out.contains("0.27") && out.contains("1.94"), "{out}");
    assert!(out.contains("Concatenate fit Linear to 2 columns"), "{out}");
    // Refused: the modes that need one column at a time. Clap refuses --global; the others come from ops.
    let (ok, _, err) = argos(&["fit", d, "--y", "y1,y2", "--concatenate", "--global"]);
    assert!(!ok && err.contains("--global"), "{err}");
    let (ok, _, err) = argos(&["fit", d, "--y", "y1,y2", "--concatenate", "--regress", "x"]);
    assert!(!ok && err.contains("does not work with --regress"), "{err}");
    let (ok, _, err) = argos(&["fit", d, "--y", "y1,y2", "--concatenate", "--rank", "Gauss"]);
    assert!(!ok && err.contains("does not work with --rank"), "{err}");
}

/// Concatenate Fit (T836): `--plot` shows every joined column, not the first one, and `--compare` and `--z` are
/// refused with a message.
#[test]
fn concatenate_plot_shows_every_column_and_compare_and_z_are_refused() {
    let dir = scratch("concat-plot");
    let data = dir.join("two.csv");
    std::fs::write(&data, "x,y1,y2\nV,V,V\n1,2.1,2.4\n2,3.9,4.3\n3,6.2,5.9\n4,7.8,8.4\n5,10.1,9.8\n").unwrap();
    let d = data.to_str().unwrap();
    let both = dir.join("both.svg");
    let (ok, _, err) = argos(&["fit", d, "--y", "y1,y2", "--concatenate", "--plot", both.to_str().unwrap()]);
    assert!(ok, "{err}");
    let svg = std::fs::read_to_string(&both).unwrap();
    assert!(svg.contains("y2"), "the joined graph shows the second column too");
    // A single fit of the first column draws that column only (the control of the test above).
    let one = dir.join("one.svg");
    let (ok, _, err) = argos(&["fit", d, "--y", "y1", "--plot", one.to_str().unwrap()]);
    assert!(ok, "{err}");
    assert!(!std::fs::read_to_string(&one).unwrap().contains("y2"), "a single fit shows its own column only");
    let (ok, _, err) = argos(&["fit", d, "--y", "y1,y2", "--concatenate", "--compare", "poly:2"]);
    assert!(!ok && err.contains("does not work with --compare"), "{err}");
    let (ok, _, err) = argos(&["fit", d, "--y", "y1,y2", "--concatenate", "--z", "x"]);
    assert!(!ok && (err.contains("--z") || err.contains("--concatenate")), "{err}");
}
