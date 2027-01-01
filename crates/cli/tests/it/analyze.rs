//! Runs the `argos` program itself on small files and checks what it prints and writes.

use std::path::{Path, PathBuf};
use std::process::Command;

/// A fresh folder in the system temp directory.
fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("argos-cli-test-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// t = 0..10 in steps of 1 (s); "flat" is 2 everywhere, "ramp" equals t.
fn data_file(dir: &Path) -> PathBuf {
    let mut text = String::from("t,flat,ramp\ns,A,A\n");
    for i in 0..=10 {
        text.push_str(&format!("{i},2,{i}\n"));
    }
    let path = dir.join("data.csv");
    std::fs::write(&path, text).unwrap();
    path
}

/// Runs `argos` and returns (success, stdout, stderr).
fn argos(args: &[&str]) -> (bool, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_argos")).args(args).output().expect("the program starts");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

#[test]
fn integrate_prints_the_areas_and_exports_the_result_sheet() {
    let dir = scratch("integrate");
    let data = data_file(&dir);
    let export = dir.join("areas.csv");
    let (ok, stdout, stderr) =
        argos(&["analyze", "integrate", data.to_str().unwrap(), "--export", export.to_str().unwrap()]);
    assert!(ok, "stderr: {stderr}");
    let lines: Vec<&str> = stdout.lines().collect();
    assert!(lines[0].starts_with("Data") && lines[0].contains("Area (C)"), "header: {}", lines[0]);
    let cells = |line: &str| line.split_whitespace().map(str::to_string).collect::<Vec<_>>();
    assert_eq!(cells(lines[1])[..5], ["B:", "flat", "20", "0", "10"]);
    assert_eq!(cells(lines[2])[..3], ["C:", "ramp", "50"]);
    assert!(lines[3].contains("2 columns") && lines[3].contains("Integrate1"));
    let exported = std::fs::read_to_string(&export).unwrap();
    let rows: Vec<&str> = exported.lines().collect();
    assert!(rows[0].starts_with("Data,Area,X start,X end"), "{}", rows[0]);
    assert!(rows.iter().any(|r| r.starts_with("B: flat,20,0,10,")), "{exported}");
}

#[test]
fn a_row_range_with_baseline_and_a_saved_project() {
    let dir = scratch("rows");
    let data = data_file(&dir);
    let project = dir.join("out.argos");
    let (ok, stdout, stderr) = argos(&[
        "analyze",
        "integrate",
        data.to_str().unwrap(),
        "--y",
        "ramp",
        "--rows",
        "3:5",
        "--save",
        project.to_str().unwrap(),
    ]);
    assert!(ok, "stderr: {stderr}");
    // Rows 3 to 5 are t = 2, 3, 4; the area under y = t is 6.
    assert!(stdout.lines().nth(1).unwrap().split_whitespace().collect::<Vec<_>>()[2..5] == ["6", "2", "4"]);
    // The saved project has the running integral next to its source, and the result sheet.
    let (ok, info, stderr) = argos(&["info", project.to_str().unwrap()]);
    assert!(ok, "stderr: {stderr}");
    assert!(info.contains("Integral of ramp"), "{info}");
    assert!(info.contains("Integrate1"), "{info}");
    // Analysing the saved project again works on a named sheet of it.
    let (ok, stdout, stderr) =
        argos(&["analyze", "stats", project.to_str().unwrap(), "--sheet", "Integrate1", "--y", "Area"]);
    assert!(ok, "stderr: {stderr}");
    assert!(stdout.contains("Mean"), "{stdout}");
}

#[test]
fn normalize_matches_a_reference_column_or_divides_by_a_reference_cell() {
    // T260: Origin's normalize methods ref and cell.
    let dir = scratch("normalize-ref");
    let data = data_file(&dir);
    let d = data.to_str().unwrap();
    let normalized = |extra: &[&str], tag: &str| -> Vec<f64> {
        let project = dir.join(format!("{tag}.argos"));
        let mut args = vec!["analyze", "normalize", d, "--y", "ramp"];
        args.extend_from_slice(extra);
        args.extend_from_slice(&["--save", project.to_str().unwrap()]);
        let (ok, _, stderr) = argos(&args);
        assert!(ok, "{args:?}: {stderr}");
        let p = argos_io::project_file::load(&project).unwrap();
        let c =
            p.workbooks().next().unwrap().sheets[0].columns.iter().find(|c| c.long_name == "Normalized ramp").unwrap();
        c.numeric().unwrap().to_vec()
    };
    // The ramp's maximum (10) is made flat's maximum (2): times 0.2.
    let v = normalized(&["--method", "ref", "--ref", "flat", "--stat", "max"], "ref");
    assert!(v.iter().enumerate().all(|(i, x)| (x - 0.2 * i as f64).abs() < 1e-12), "{v:?}");
    // Divided by flat's third cell (2).
    let v = normalized(&["--method", "cell", "--ref", "flat", "--row", "3"], "cell");
    assert_eq!(v[8], 4.0);
}

#[test]
fn the_fft_filter_and_the_b_spline_can_be_chosen() {
    let dir = scratch("fft-bspline");
    let data = data_file(&dir);
    let out = dir.join("out.csv");
    // A constant column goes through the FFT filter unchanged.
    let (ok, _, stderr) = argos(&[
        "analyze",
        "smooth",
        data.to_str().unwrap(),
        "--y",
        "flat",
        "--method",
        "fft",
        "--points",
        "3",
        "--export",
        out.to_str().unwrap(),
    ]);
    assert!(ok, "stderr: {stderr}");
    let text = std::fs::read_to_string(&out).unwrap();
    assert!(text.lines().any(|l| l == "5,2,2,5"), "{text}");

    // The interpolating B-spline reproduces a straight line.
    let (ok, _, stderr) = argos(&[
        "analyze",
        "interpolate",
        data.to_str().unwrap(),
        "--y",
        "ramp",
        "--method",
        "bspline",
        "--points",
        "5",
        "--export",
        out.to_str().unwrap(),
    ]);
    assert!(ok, "stderr: {stderr}");
    let text = std::fs::read_to_string(&out).unwrap();
    // T302: the result is a column at the end of the input's sheet (row 2: t 1, flat 2, ramp 1, and the
    // interpolated value 2.5 at X 2.5 of the 5-point grid).
    assert!(text.lines().any(|l| l == "1,2,1,2.5"), "{text}");

    // A smoothing factor above zero gives a smoothing spline; a negative one is refused.
    let (ok, _, stderr) = argos(&[
        "analyze",
        "interpolate",
        data.to_str().unwrap(),
        "--y",
        "ramp",
        "--method",
        "bspline",
        "--smoothing",
        "0.5",
        "--points",
        "5",
        "--export",
        out.to_str().unwrap(),
    ]);
    assert!(ok, "stderr: {stderr}");
    let text = std::fs::read_to_string(&out).unwrap();
    // Row 2 of the result column (the fourth column, after the names, units and comments lines).
    let middle: f64 = text.lines().nth(4).unwrap().split(',').nth(3).unwrap().parse().unwrap();
    assert!((middle - 2.5).abs() < 1e-9, "{text}");
    let (ok, _, stderr) = argos(&[
        "analyze",
        "interpolate",
        data.to_str().unwrap(),
        "--y",
        "ramp",
        "--method",
        "bspline",
        "--smoothing=-0.5",
    ]);
    assert!(!ok);
    assert!(stderr.contains("smoothing factor"), "{stderr}");
}

#[test]
fn smooth_sort_and_filter_write_what_they_say() {
    let dir = scratch("misc");
    let data = data_file(&dir);
    let out = dir.join("out.csv");
    let (ok, _, stderr) = argos(&[
        "analyze",
        "smooth",
        data.to_str().unwrap(),
        "--y",
        "ramp",
        "--method",
        "average",
        "--points",
        "3",
        "--export",
        out.to_str().unwrap(),
    ]);
    assert!(ok, "stderr: {stderr}");
    let text = std::fs::read_to_string(&out).unwrap();
    assert!(text.lines().next().unwrap().ends_with("ramp,Smoothed ramp"), "{text}");
    // A moving average of a straight line is the line itself.
    assert!(text.lines().any(|l| l == "5,2,5,5"), "{text}");

    let (ok, stdout, stderr) = argos(&[
        "analyze",
        "sort",
        data.to_str().unwrap(),
        "--by",
        "ramp",
        "--descending",
        "--export",
        out.to_str().unwrap(),
    ]);
    assert!(ok, "stderr: {stderr}");
    assert!(stdout.contains("sorted by column ramp"));
    assert_eq!(std::fs::read_to_string(&out).unwrap().lines().nth(2), Some("10,2,10"));

    let (ok, stdout, stderr) = argos(&[
        "analyze",
        "filter",
        data.to_str().unwrap(),
        "--where",
        "col(ramp) > 7 && col(t) < 10",
        "--export",
        out.to_str().unwrap(),
    ]);
    assert!(ok, "stderr: {stderr}");
    assert!(stdout.contains("kept 2 of 11 rows"), "{stdout}");
    let kept: Vec<String> = std::fs::read_to_string(&out).unwrap().lines().skip(2).map(str::to_string).collect();
    assert_eq!(kept, ["8,2,8", "9,2,9"]);

    // T785: Origin's whole-number remainder, multiples and bits in a condition.
    let filter = |condition: &str| {
        let (ok, _, stderr) = argos(&[
            "analyze",
            "filter",
            data.to_str().unwrap(),
            "--where",
            condition,
            "--export",
            out.to_str().unwrap(),
        ]);
        assert!(ok, "{condition}: {stderr}");
        let text = std::fs::read_to_string(&out).unwrap();
        text.lines().skip(2).map(|l| l.split(',').next().unwrap().to_string()).collect::<Vec<_>>()
    };
    assert_eq!(filter("mod(col(t), 5) == 0"), ["0", "5", "10"]);
    // T808: an option written wrong is refused with the reason.
    for (condition, why) in
        [("col(ramp) > median(col(ramp), 9)", "method of median"), ("col(ramp) > diff(col(ramp), 9)", "n of diff")]
    {
        let (ok, _, stderr) = argos(&["analyze", "filter", data.to_str().unwrap(), "--where", condition]);
        assert!(!ok && stderr.contains(why), "{condition}: {stderr}");
    }
    assert_eq!(filter("ceil(col(t), 4) == 8 && bitand(col(t), 1)"), ["5", "7"]);
    assert_eq!(filter("convert(col(t), \"m\", \"cm\") > 850"), ["9", "10"]);
    // T786: the rows beyond a critical value, by its probability and by its point.
    assert_eq!(filter("chi2cdf(col(t), 3, 1) < 0.05"), ["8", "9", "10"]);
    assert_eq!(filter("col(t) > chi2inv(0.95, 3)"), ["8", "9", "10"]);
}

#[test]
fn mistakes_give_a_message_and_a_failure_code() {
    let dir = scratch("errors");
    let data = data_file(&dir);
    let d = data.to_str().unwrap();
    for (args, expect) in [
        (vec!["analyze", "integrate", d, "--rows", "9-12"], "not a valid row range"),
        (vec!["analyze", "integrate", d, "--rows", "40:50"], "not a valid range"),
        (vec!["analyze", "integrate", d, "--y", "nope"], "column 'nope' was not found"),
        (vec!["analyze", "differentiate", d, "--order", "0"], "between 1 and 9"),
        (vec!["analyze", "normalize", d, "--method", "divide"], "--value"),
        (vec!["analyze", "normalize", d, "--method", "ref"], "--ref COLUMN"),
        (vec!["analyze", "normalize", d, "--method", "cell", "--ref", "flat", "--row", "0"], "counts from 1"),
        (vec!["analyze", "baseline", d, "--line", "1,2,3"], "four numbers"),
        (vec!["analyze", "filter", d, "--where", "col(zzz) > 1"], "zzz"),
        (vec!["analyze", "interpolate", d, "--x-min", "1"], "both --x-min and --x-max"),
    ] {
        let (ok, _, stderr) = argos(&args);
        assert!(!ok, "{args:?} should fail");
        assert!(stderr.contains(expect), "{args:?}: expected '{expect}' in: {stderr}");
    }
}

#[test]
fn integrate_ranges_prints_one_row_per_interval_and_column() {
    let dir = scratch("ranges");
    let data = data_file(&dir);
    let export = dir.join("ranges.csv");
    let (ok, stdout, stderr) = argos(&[
        "analyze",
        "integrate",
        data.to_str().unwrap(),
        "--y",
        "ramp",
        "--ranges",
        "0:4,4:10",
        "--row-ranges",
        "1:3",
        "--export",
        export.to_str().unwrap(),
    ]);
    assert!(ok, "stderr: {stderr}");
    let lines: Vec<&str> = stdout.lines().collect();
    assert!(lines[0].contains("Absolute area") && lines[0].contains("Peak X"), "{}", lines[0]);
    assert!(lines[1].contains("range 1") && lines[2].contains("range 2") && lines[3].contains("range 3"), "{stdout}");
    // y = t: the areas under 0..4, 4..10 and rows 1..3 (t = 0..2) are 8, 42 and 2. In the
    // exported sheet the label comes first, then First row, Last row, X start, X end, Area (counted here from the right, after a units row).
    let exported = std::fs::read_to_string(&export).unwrap();
    let areas: Vec<&str> = exported.lines().skip(2).map(|l| l.rsplit(',').nth(4).unwrap()).collect();
    assert_eq!(areas, ["8", "42", "2"], "{exported}");
}

#[test]
fn subtract_ref_and_math_use_a_reference_from_another_file() {
    let dir = scratch("math");
    let data = data_file(&dir);
    // reference: x = 2, 4, 6 and y = x / 2
    let blank = dir.join("blank.csv");
    std::fs::write(&blank, "t,ref\ns,A\n2,1\n4,2\n6,3\n").unwrap();
    let export = dir.join("sub.csv");
    let (ok, stdout, stderr) = argos(&[
        "analyze",
        "subtract-ref",
        data.to_str().unwrap(),
        "--y",
        "ramp",
        "--ref",
        "ref",
        "--ref-file",
        blank.to_str().unwrap(),
        "--export",
        export.to_str().unwrap(),
    ]);
    assert!(ok, "stderr: {stderr}");
    assert!(stdout.contains("Subtract reference"), "{stdout}");
    let rows: Vec<String> = std::fs::read_to_string(&export).unwrap().lines().skip(3).map(str::to_string).collect();
    // t, flat, ramp, then the new column behind its source: ramp minus the reference (x / 2)
    assert_eq!(rows[0], "0,2,0,0");
    assert_eq!(rows[10], "10,2,10,5");
    // Common range only: a new sheet with t = 2..6.
    let out = dir.join("common.csv");
    let (ok, _, stderr) = argos(&[
        "analyze",
        "math",
        data.to_str().unwrap(),
        "--y",
        "ramp",
        "--op",
        "divide",
        "--ref",
        "ref",
        "--ref-file",
        blank.to_str().unwrap(),
        "--common",
        "--export",
        out.to_str().unwrap(),
    ]);
    assert!(ok, "stderr: {stderr}");
    let text = std::fs::read_to_string(&out).unwrap();
    let body: Vec<&str> = text.lines().skip(3).collect();
    assert_eq!(body.len(), 5, "{text}");
    assert!(body.iter().all(|l| l.ends_with(",2")), "{text}");
    // A constant, with a negative value.
    let (ok, stdout, stderr) = argos(&["analyze", "math", data.to_str().unwrap(), "--y", "ramp", "--value", "-3"]);
    assert!(ok, "stderr: {stderr}");
    assert!(stdout.contains("Curve math"), "{stdout}");
}

#[test]
fn column_math_goes_row_by_row() {
    let dir = scratch("column-math");
    let data = data_file(&dir);
    let out = dir.join("colmath.csv");
    // ramp minus flat (2), row by row; Add is the default operator as in Origin.
    let (ok, stdout, stderr) = argos(&[
        "analyze",
        "column-math",
        data.to_str().unwrap(),
        "--y",
        "ramp",
        "--op",
        "subtract",
        "--ref",
        "flat",
        "--export",
        out.to_str().unwrap(),
    ]);
    assert!(ok, "stderr: {stderr}");
    assert!(stdout.contains("Column math"), "{stdout}");
    let rows: Vec<String> = std::fs::read_to_string(&out).unwrap().lines().skip(3).map(str::to_string).collect();
    assert_eq!(rows[0], "0,2,0,-2");
    assert_eq!(rows[10], "10,2,10,8");
    let (ok, _, stderr) =
        argos(&["analyze", "column-math", data.to_str().unwrap(), "--y", "ramp", "--value", "1", "--common"]);
    assert!(!ok && stderr.contains("row by row"), "{stderr}");
}

#[test]
fn convolution_and_signal_correlation_write_a_new_sheet() {
    let dir = scratch("signal");
    let data = data_file(&dir);
    let out = dir.join("conv.csv");
    let (ok, stdout, stderr) = argos(&[
        "analyze",
        "convolution",
        data.to_str().unwrap(),
        "--y",
        "ramp",
        "--response",
        "flat",
        "--export",
        out.to_str().unwrap(),
    ]);
    assert!(ok, "stderr: {stderr}");
    assert!(stdout.contains("Convolution"), "{stdout}");
    let rows: Vec<String> = std::fs::read_to_string(&out).unwrap().lines().skip(3).map(str::to_string).collect();
    assert_eq!(rows.len(), 21, "11 + 11 - 1");
    // 0..10 convolved with eleven 2s: 0, 2, 6, ...
    assert_eq!(rows[..3], ["0,0", "1,2", "2,6"]);
    let out = dir.join("corr.csv");
    let (ok, _, stderr) = argos(&[
        "analyze",
        "signal-correlation",
        data.to_str().unwrap(),
        "--y",
        "ramp",
        "--with",
        "ramp",
        "--circular",
        "--export",
        out.to_str().unwrap(),
    ]);
    assert!(ok, "stderr: {stderr}");
    // Names and comments (no units row: lags and correlations have none), then the values.
    let rows: Vec<String> = std::fs::read_to_string(&out).unwrap().lines().skip(2).map(str::to_string).collect();
    assert_eq!(rows.len(), 11, "circular: lags 0 to 10");
    // Origin's circular order starts from the far end: lag 0 holds sum a[j - 1] a[j] = 330.
    assert_eq!(rows[0], "0,330");
}

#[test]
fn fft_writes_a_spectrum() {
    let dir = scratch("fft");
    let data = data_file(&dir);
    let out = dir.join("fft.csv");
    let (ok, stdout, stderr) = argos(&[
        "analyze",
        "fft",
        data.to_str().unwrap(),
        "--y",
        "flat",
        "--window",
        "hanning",
        "--export",
        out.to_str().unwrap(),
    ]);
    assert!(ok, "stderr: {stderr}");
    assert!(stdout.contains("FFT"), "{stdout}");
    let text = std::fs::read_to_string(&out).unwrap();
    assert!(text.starts_with("Frequency,Real,Imaginary,Magnitude,Amplitude,Phase,Power,dB"), "{text}");
    // A constant 2 with the amplitude-corrected window: amplitude 2 at frequency 0.
    let first = text.lines().find(|l| l.starts_with("0,")).unwrap();
    assert_eq!(first.split(',').nth(4), Some("2"), "{text}");
}

#[test]
fn ifft_of_two_columns() {
    let dir = scratch("ifft");
    let data = data_file(&dir);
    let out = dir.join("ifft.csv");
    // ramp as the real part and flat (2) as the imaginary part, in FFT order.
    let (ok, stdout, stderr) = argos(&[
        "analyze",
        "ifft",
        data.to_str().unwrap(),
        "--y",
        "ramp",
        "--imaginary",
        "flat",
        "--no-shift",
        "--export",
        out.to_str().unwrap(),
    ]);
    assert!(ok, "stderr: {stderr}");
    assert!(stdout.contains("IFFT"), "{stdout}");
    let text = std::fs::read_to_string(&out).unwrap();
    assert!(text.starts_with("Time,Real,Imaginary,Amplitude,Phase"), "{text}");
    // Row 0 is the mean of each part: 5 + 2i.
    let row0 = text.lines().find(|l| l.starts_with("0,")).unwrap();
    assert!(row0.starts_with("0,5,2,"), "{row0}");
}

#[test]
fn ifft_without_y_leaves_the_imaginary_column_out() {
    let dir = scratch("ifft_default");
    let data = data_file(&dir);
    let out = dir.join("ifft_default.csv");
    // No --y: the default columns are flat and ramp; flat is the imaginary part, so only ramp is a signal.
    let (ok, stdout, stderr) = argos(&[
        "analyze",
        "ifft",
        data.to_str().unwrap(),
        "--imaginary",
        "flat",
        "--no-shift",
        "--export",
        out.to_str().unwrap(),
    ]);
    assert!(ok, "stderr: {stderr}");
    // One signal: the imaginary part is not inverted as a signal of its own (T765).
    assert!(!stdout.contains("IFFT of flat"), "{stdout}");
    let text = std::fs::read_to_string(&out).unwrap();
    assert!(text.starts_with("Time,Real,Imaginary,Amplitude,Phase"), "{text}");
    let row0 = text.lines().find(|l| l.starts_with("0,")).unwrap();
    assert!(row0.starts_with("0,5,2,"), "{row0}");
}

/// T765: a complex signal, the graphs, and an inverse that undoes the window.
#[test]
fn a_complex_signal_through_fft_and_back() {
    let dir = scratch("fft-complex");
    let path = dir.join("iq.csv");
    let rows = [(1.0, 0.5), (3.0, -1.0), (-2.0, 2.0), (4.0, 0.0), (0.0, 3.0)];
    let text: String = rows.iter().enumerate().map(|(i, (a, b))| format!("{},{a},{b}\n", i as f64 * 0.5)).collect();
    std::fs::write(&path, format!("t,re,im\n{text}")).unwrap();
    let (file, project) = (path.to_str().unwrap(), dir.join("fft.argos"));
    let fft = ["analyze", "fft", file, "--y", "re", "--imaginary", "im", "--window", "hanning"];
    let (ok, out, err) =
        argos(&[&fft[..], &["--graphs", "amplitude-phase,db", "--save", project.to_str().unwrap()]].concat());
    assert!(ok, "{err}");
    assert!(out.contains("FFT of B + i C") || out.contains("FFT1"), "{out}");
    let sheet = dir.join("back.csv");
    let (ok, out, err) = argos(&[
        "analyze",
        "ifft",
        project.to_str().unwrap(),
        "--sheet",
        "FFT1",
        "--y",
        "Real",
        "--imaginary",
        "Imaginary",
        "--window",
        "hanning",
        "--undo-window",
        "--export",
        sheet.to_str().unwrap(),
    ]);
    assert!(ok, "{err}");
    assert!(out.contains("rows 1 and 5 of the result are missing"), "{out}");
    let text = std::fs::read_to_string(&sheet).unwrap();
    for (i, line) in text.lines().filter(|l| l.starts_with(|c: char| c.is_ascii_digit())).enumerate() {
        let v: Vec<Option<f64>> = line.split(',').map(|c| c.parse().ok()).collect();
        assert!((v[0].unwrap() - i as f64 * 0.5).abs() < 1e-12, "{text}");
        match (v[1], v[2]) {
            (Some(a), Some(b)) => assert!((a - rows[i].0).abs() < 1e-12 && (b - rows[i].1).abs() < 1e-12, "{text}"),
            _ => assert!(i == 0 || i == 4, "{text}"),
        }
    }
    let (ok, _, err) = argos(&[&fft[..], &["--one-sided"]].concat());
    assert!(!ok && err.contains("needs a real signal"), "{err}");
}

#[test]
fn fft_filter_adds_a_column() {
    let dir = scratch("fft-filter");
    let data = data_file(&dir);
    let out = dir.join("filtered.csv");
    let (ok, stdout, stderr) = argos(&[
        "analyze",
        "fft-filter",
        data.to_str().unwrap(),
        "--y",
        "flat",
        "--type",
        "high-pass",
        "--cutoff",
        "0.1",
        "--export",
        out.to_str().unwrap(),
    ]);
    assert!(ok, "stderr: {stderr}");
    assert!(stdout.contains("FFT filter"), "{stdout}");
    // The high pass keeps the offset of a constant: still 2 beside the input.
    let text = std::fs::read_to_string(&out).unwrap();
    let row = text.lines().find(|l| l.starts_with("0,")).unwrap();
    assert!(row.starts_with("0,2,2,"), "{text}");
}

#[test]
fn envelope_writes_both_curves_to_a_new_sheet() {
    let dir = scratch("envelope");
    let y = [0.0, 2.0, 1.0, 3.0, 0.5, 4.0, 0.2, 2.0, 1.0, 5.0, 4.0, 3.0];
    let mut text = String::from("t,y\n");
    for (i, v) in y.iter().enumerate() {
        text.push_str(&format!("{i},{v}\n"));
    }
    let data = dir.join("peaks.csv");
    std::fs::write(&data, text).unwrap();
    let out = dir.join("env.csv");
    let (ok, stdout, stderr) = argos(&[
        "analyze",
        "envelope",
        data.to_str().unwrap(),
        "--y",
        "y",
        "--type",
        "both",
        "--npts",
        "1",
        "--export",
        out.to_str().unwrap(),
    ]);
    assert!(ok, "stderr: {stderr}");
    assert!(stdout.contains("Envelope"), "{stdout}");
    let text = std::fs::read_to_string(&out).unwrap();
    let rows: Vec<&str> = text.lines().filter(|l| l.starts_with("0,") || l.starts_with("9,")).collect();
    // Origin: the upper curve starts at 1.6138392857142858 and passes through the peak 5 at row 9.
    assert!(rows[0].starts_with("0,1.61383928571429,0,1.5"), "{text}");
    assert!(rows[1].starts_with("9,5,9,"), "{text}");
    // Too few extremes: refused.
    let (ok, _, stderr) = argos(&["analyze", "envelope", data.to_str().unwrap(), "--y", "y", "--npts", "10"]);
    assert!(!ok && stderr.contains("extreme"), "{stderr}");
}

#[test]
fn coherence_writes_frequency_and_coherence() {
    let dir = scratch("coherence");
    let data = data_file(&dir);
    let out = dir.join("coherence.csv");
    let (ok, stdout, stderr) = argos(&[
        "analyze",
        "coherence",
        data.to_str().unwrap(),
        "--y",
        "ramp",
        "--with",
        "ramp",
        "--fft-len",
        "8",
        "--win-len",
        "8",
        "--overlap",
        "4",
        "--window",
        "hanning",
        "--interval",
        "0.5",
        "--export",
        out.to_str().unwrap(),
    ]);
    assert!(ok, "stderr: {stderr}");
    assert!(stdout.contains("Coherence"), "{stdout}");
    // A signal with itself has coherence 1 at every frequency: 0 to 1 in steps of 0.25.
    let text = std::fs::read_to_string(&out).unwrap();
    let rows: Vec<&str> =
        text.lines().filter(|l| l.contains(',') && l.starts_with(|c: char| c.is_ascii_digit())).collect();
    assert_eq!(rows.len(), 5, "{text}");
    assert_eq!(rows[0], "0,1", "{text}");
    assert_eq!(rows[4], "1,1", "{text}");
    // A window longer than the FFT is refused.
    let (ok, _, _) = argos(&[
        "analyze",
        "coherence",
        data.to_str().unwrap(),
        "--y",
        "ramp",
        "--with",
        "flat",
        "--fft-len",
        "8",
        "--win-len",
        "16",
    ]);
    assert!(!ok);
}

#[test]
fn decimate_writes_every_nth_point_to_a_new_sheet() {
    let dir = scratch("decimate");
    let data = data_file(&dir);
    let out = dir.join("decimated.csv");
    let (ok, stdout, stderr) = argos(&[
        "analyze",
        "decimate",
        data.to_str().unwrap(),
        "--y",
        "ramp",
        "--factor",
        "2",
        "--export",
        out.to_str().unwrap(),
    ]);
    assert!(ok, "stderr: {stderr}");
    assert!(stdout.contains("Decimation"), "{stdout}");
    let rows: Vec<String> = std::fs::read_to_string(&out).unwrap().lines().skip(3).map(str::to_string).collect();
    assert_eq!(rows, ["0,0", "2,2", "4,4", "6,6", "8,8", "10,10"]);
    // Origin refuses a factor of 3 on 11 points.
    let (ok, _, stderr) = argos(&["analyze", "decimate", data.to_str().unwrap(), "--y", "ramp", "--factor", "3"]);
    assert!(!ok && stderr.contains("at least 30 points"), "{stderr}");
}

#[test]
fn trace_interp_resamples_a_loop_into_a_new_sheet() {
    let dir = scratch("trace-interp");
    // Origin's loop: equal Y neighbours merge, leaving the diamond (1,0) (3,1) (1,2) (-1,1)
    let data = dir.join("loop.csv");
    std::fs::write(
        &data,
        "v,i
V,A
0,0
2,0
3,1
2,2
0,2
-1,1
",
    )
    .unwrap();
    let out = dir.join("trace.csv");
    let (ok, stdout, stderr) = argos(&[
        "analyze",
        "trace-interp",
        data.to_str().unwrap(),
        "--y",
        "i",
        "--points",
        "10",
        "--export",
        out.to_str().unwrap(),
    ]);
    assert!(ok, "stderr: {stderr}");
    assert!(stdout.contains("Trace interpolation"), "{stdout}");
    // T326: the X and Y go to the end of the input sheet (v, i, InterpolatedX1, InterpolatedY1).
    let rows: Vec<String> = std::fs::read_to_string(&out).unwrap().lines().skip(3).map(str::to_string).collect();
    assert_eq!(rows.len(), 10);
    let last_two =
        |r: &str| r.rsplitn(3, ',').take(2).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join(",");
    assert_eq!(
        (last_two(&rows[0]), last_two(&rows[3]), last_two(&rows[9])),
        ("1,0".into(), "3,1".into(), "-1,1".into())
    );
    // One point is no trace.
    let (ok, _, stderr) = argos(&["analyze", "trace-interp", data.to_str().unwrap(), "--y", "i", "--points", "1"]);
    assert!(!ok && !stderr.is_empty());
}

#[test]
fn deconvolution_and_stft_write_a_new_sheet() {
    let dir = scratch("deconv-stft");
    let data = data_file(&dir);
    let d = data.to_str().unwrap();
    let out = dir.join("deconv.csv");
    let o = out.to_str().unwrap();
    let (ok, stdout, stderr) =
        argos(&["analyze", "deconvolution", d, "--y", "flat", "--response", "ramp", "--circular", "--export", o]);
    assert!(ok, "stderr: {stderr}");
    assert!(stdout.contains("Deconvolution"), "{stdout}");
    let rows = std::fs::read_to_string(&out).unwrap().lines().skip(3).count();
    assert_eq!(rows, 11, "circular: as many values as the signal");
    // Linear (the default, as Origin): N - m + 1 values, one here.
    let (ok, _, stderr) = argos(&["analyze", "deconvolution", d, "--y", "flat", "--response", "ramp", "--export", o]);
    assert!(ok, "stderr: {stderr}");
    assert_eq!(std::fs::read_to_string(&out).unwrap().lines().skip(3).count(), 1);
    // Eleven 2s have zeros in their spectrum over 11 points: nothing can be divided by it.
    let (ok, _, stderr) = argos(&["analyze", "deconvolution", d, "--y", "ramp", "--response", "flat", "--circular"]);
    assert!(!ok && stderr.contains("zero"), "{stderr}");
    let out = dir.join("stft.csv");
    let o = out.to_str().unwrap();
    let (ok, stdout, stderr) = argos(&[
        "analyze",
        "stft",
        d,
        "--y",
        "ramp",
        "--window-len",
        "4",
        "--fft-len",
        "8",
        "--overlap",
        "2",
        "--export",
        o,
    ]);
    assert!(ok, "stderr: {stderr}");
    assert!(stdout.contains("STFT"), "{stdout}");
    let text = std::fs::read_to_string(&out).unwrap();
    let rows: Vec<&str> = text.lines().skip(3).collect();
    assert_eq!(rows.len(), 5, "0 to the Nyquist frequency of 8 points");
    assert_eq!(rows[0].split(',').count(), 5, "frequency and four segments");
    let (ok, _, stderr) = argos(&["analyze", "stft", d, "--y", "ramp"]);
    assert!(!ok && stderr.contains("window length"), "11 points, a 64-point window: {stderr}");
}

/// T292: `--matrix` writes the STFT's matrix book and its heat map into the project; without it the project has no
/// matrix, and the worksheet is the same either way.
#[test]
fn stft_matrix_saves_a_matrix_window() {
    let dir = scratch("stft-matrix");
    let data = data_file(&dir);
    let d = data.to_str().unwrap();
    let common = ["analyze", "stft", d, "--y", "ramp", "--window-len", "4", "--fft-len", "8", "--overlap", "2"];
    let plain_csv = dir.join("plain.csv");
    let plain_project = dir.join("plain.argos");
    let (ok, _, stderr) = argos(&[&common[..], &["--export", plain_csv.to_str().unwrap()]].concat());
    assert!(ok, "stderr: {stderr}");
    let (ok, _, stderr) = argos(&[&common[..], &["--save", plain_project.to_str().unwrap()]].concat());
    assert!(ok, "stderr: {stderr}");
    let p = argos_io::project_file::load(&plain_project).unwrap();
    assert!(p.matrix_books().next().is_none(), "no matrix without --matrix");

    let csv = dir.join("matrix.csv");
    let project = dir.join("matrix.argos");
    let (ok, _, stderr) = argos(
        &[&common[..], &["--matrix", "--export", csv.to_str().unwrap(), "--save", project.to_str().unwrap()]].concat(),
    );
    assert!(ok, "stderr: {stderr}");
    assert_eq!(std::fs::read_to_string(&csv).unwrap(), std::fs::read_to_string(&plain_csv).unwrap());
    let p = argos_io::project_file::load(&project).unwrap();
    let books: Vec<_> = p.matrix_books().collect();
    assert_eq!(books.len(), 1, "one matrix book");
    assert_eq!((books[0].sheets[0].rows, books[0].sheets[0].cols), (5, 4));
    assert!(p.graphs().next().is_some(), "the heat map is a graph of the project");
}

#[test]
fn hilbert_adds_a_column() {
    let dir = scratch("hilbert");
    let data = data_file(&dir);
    let (ok, stdout, stderr) = argos(&["analyze", "hilbert", data.to_str().unwrap(), "--y", "ramp"]);
    assert!(ok, "stderr: {stderr}");
    assert!(stdout.contains("Hilbert transform"), "{stdout}");
}

#[test]
fn level_crossing_lists_the_crossings() {
    let dir = scratch("level-crossing");
    let data = data_file(&dir);
    let out = dir.join("lx.csv");
    let (ok, stdout, stderr) = argos(&[
        "analyze",
        "level-crossing",
        data.to_str().unwrap(),
        "--y",
        "ramp",
        "--level",
        "2.5",
        "--row",
        "right",
        "--details",
        "--export",
        out.to_str().unwrap(),
    ]);
    assert!(ok, "stderr: {stderr}");
    assert!(stdout.contains("Level crossing") && stdout.contains("C reaches Y = 2.5 once"), "{stdout}");
    let text = std::fs::read_to_string(&out).unwrap();
    assert!(text.lines().next().unwrap().contains("CrossingX1"), "{text}");
    // t, flat, ramp, then X, direction, the right-hand row (X 2.5 lies between rows 3 and 4) and Y.
    assert!(text.lines().any(|l| l == "0,2,0,2.5,1,4,2.5"), "{text}");
}

#[test]
fn curve_math_and_range_mistakes_are_explained() {
    let dir = scratch("math-errors");
    let data = data_file(&dir);
    let d = data.to_str().unwrap();
    for (args, expect) in [
        (vec!["analyze", "math", d], "--value NUMBER or --ref COLUMN"),
        (vec!["analyze", "subtract-ref", d, "--value", "1"], "--ref COLUMN"),
        (vec!["analyze", "math", d, "--op", "divide", "--value", "0"], "divide by 0"),
        (vec!["analyze", "math", d, "--ref", "nope"], "'nope' was not found"),
        (vec!["analyze", "integrate", d, "--ranges", "1-4"], "not a valid X range"),
        (vec!["analyze", "integrate", d, "--ranges", "1:4", "--absolute"], "do not apply"),
    ] {
        let (ok, _, stderr) = argos(&args);
        assert!(!ok, "{args:?} should fail");
        assert!(stderr.contains(expect), "{args:?}: expected '{expect}' in: {stderr}");
    }
}

#[test]
fn info_shows_a_date_time_column_and_the_option_keeps_text() {
    let dir = scratch("dates");
    let path = dir.join("icp.csv");
    std::fs::write(&path, "Time,Cu\n2026-11-11 13:45:10,1.25\n2026-11-11 13:47:42,12.5\n2026-11-11 13:50:15,24.9\n")
        .unwrap();
    let (ok, stdout, stderr) = argos(&["info", path.to_str().unwrap()]);
    assert!(ok, "stderr: {stderr}");
    assert!(stdout.contains(" date ") && stdout.contains("<2026-11-11 13:45:10 to 2026-11-11 13:50:15>"), "{stdout}");
    let (ok, stdout, _) = argos(&["info", path.to_str().unwrap(), "--dates-as-text"]);
    assert!(ok);
    assert!(stdout.contains(" text") && !stdout.contains(" date "), "{stdout}");
}

/// Two Gauss peaks (centres 6 and 13) on a sloped baseline, one X and one Y column.
fn peak_file(dir: &Path) -> PathBuf {
    let mut text = String::from("t,i\ns,A\n");
    for k in 0..400 {
        let x = k as f64 * 0.05;
        let g = |c: f64, s: f64, h: f64| h * (-(x - c) * (x - c) / (2.0 * s * s)).exp();
        text.push_str(&format!("{x},{}\n", 0.1 + 0.01 * x + g(6.0, 0.4, 1.0) + g(13.0, 0.5, 0.6)));
    }
    let path = dir.join("peaks.csv");
    std::fs::write(&path, text).unwrap();
    path
}

#[test]
fn peaks_chain_integrates_and_fits_every_peak() {
    let dir = scratch("peakchain");
    let data = peak_file(&dir);
    let export = dir.join("result.csv");
    let (ok, stdout, stderr) = argos(&[
        "analyze",
        "peaks",
        data.to_str().unwrap(),
        "--baseline",
        "minima",
        "--baseline-points",
        "4",
        "--min-height",
        "0.3",
        "--integrate",
        "--fit",
        "gauss",
        "--export",
        export.to_str().unwrap(),
    ]);
    assert!(ok, "stderr: {stderr}");
    assert!(stdout.contains("Area (C)") && stdout.contains("Fit center"), "{stdout}");
    assert!(stdout.contains("Peak 1 of") && stdout.contains("Peak 2 of"), "{stdout}");
    assert!(stdout.contains("Gauss fit of 2 peaks") && stdout.contains("PeakAnalysis1"), "{stdout}");
    let exported = std::fs::read_to_string(&export).unwrap();
    assert!(exported.lines().next().unwrap().contains("Area"), "{exported}");

    // Origin's Voigt as the peak shape.
    let (ok, stdout, stderr) =
        argos(&["analyze", "peaks", data.to_str().unwrap(), "--min-height", "0.3", "--fit", "voigt"]);
    assert!(ok, "stderr: {stderr}");
    assert!(stdout.contains("Voigt fit of 2 peaks") && stdout.contains("Fit FWHM"), "{stdout}");

    // A function per peak: the first Lorentz, the rest the --fit function.
    let (ok, stdout, stderr) = argos(&[
        "analyze",
        "peaks",
        data.to_str().unwrap(),
        "--min-height",
        "0.3",
        "--fit",
        "gauss",
        "--fit-shapes",
        "lorentz",
    ]);
    assert!(ok, "stderr: {stderr}");
    assert!(stdout.contains("Lorentz+Gauss fit of 2 peaks"), "{stdout}");
    let (ok, _, stderr) =
        argos(&["analyze", "peaks", data.to_str().unwrap(), "--min-height", "0.3", "--fit-shapes", "voigt"]);
    assert!(!ok && stderr.contains("--fit"), "the per-peak list needs --fit: {stderr}");

    // Without any chain option the plain peak finder runs, as before.
    let (ok, stdout, _) = argos(&["analyze", "peaks", data.to_str().unwrap()]);
    assert!(ok && stdout.contains("Peaks1") && !stdout.contains("Area"), "{stdout}");

    let (ok, _, stderr) = argos(&["analyze", "peaks", data.to_str().unwrap(), "--baseline", "anchors"]);
    assert!(!ok && stderr.contains("--anchors"), "{stderr}");
}

/// T800: the quantities, fixed windows, fitted properties, bounds and functions of the Peak Analyzer.
#[test]
fn analyze_peaks_writes_the_chosen_results() {
    let dir = scratch("peakresults");
    let data = peak_file(&dir);
    let run = |more: &str| {
        let mut args = vec!["analyze", "peaks", data.to_str().unwrap(), "--min-height", "0.3"];
        args.extend(more.split_whitespace());
        argos(&args)
    };
    let (ok, stdout, stderr) =
        run("--integrate --window-width 1:1.5 --from-zero --first-peaks 1 --quantities curve-area,centroid");
    assert!(ok, "{stderr}");
    assert!(stdout.contains("Curve Area (C)") && stdout.contains("Centroid (s)"), "{stdout}");
    assert!(stdout.contains("Peak 1 of") && !stdout.contains("Peak 2 of"), "{stdout}");
    let limits = |row: &str| -> Vec<f64> {
        let line = stdout.lines().find(|l| l.starts_with(row)).unwrap();
        line.split_whitespace().rev().take(5).map(|v| v.parse().unwrap()).collect()
    };
    // From the right: centroid, curve area, right limit, left limit, FWHM.
    let v = limits("Peak 1 of");
    assert!((v[2] - v[3] - 2.5).abs() < 1e-9, "{v:?}");

    let (ok, stdout, stderr) = run(
        "--fit GaussMod --properties skew,resolution --width-at 10 --area-to -0.5 --width-bounds 50 --bounds-percent",
    );
    assert!(ok, "{stderr}");
    for name in ["WidthAtP (10%) (s)", "CumArea (-0.5) (C)", "Skew", "Resolution", "Standard Error", "Peak_Parameters1"]
    {
        assert!(stdout.contains(name), "no {name} in {stdout}");
    }
    assert!(stdout.contains("GaussMod  t0"), "{stdout}");
    // Gauss alone prints its parameters only when asked.
    assert!(!run("--fit gauss").1.contains("Standard Error"));
    assert!(run("--fit gauss --parameters").1.contains("Gauss     xc"));

    for (bad, why) in [
        ("--fit nosuch", "possible values"),
        ("--quantities centroid", "--integrate"),
        ("--properties skew", "--fit"),
        ("--fit gauss --window-width 1", "--integrate"),
        ("--integrate --window-width 0", "not both 0"),
        ("--integrate --window-width x", "--window-width takes"),
        ("--integrate --window-width 1 --limits half-height", "cannot be used with"),
        ("--integrate --limits anchor-points", "User Defined"),
        ("--integrate --first-peaks 0", "1 or more"),
        ("--fit gauss --bounds-percent", "--center-bounds"),
        ("--fit gauss --width-at 100", "below 100"),
    ] {
        let (ok, _, stderr) = run(bad);
        assert!(!ok && stderr.contains(why), "{bad}: {stderr}");
    }
}

/// Two groups of five measurements (untreated and treated), one X-less sheet.
fn groups_file(dir: &Path) -> PathBuf {
    let path = dir.join("groups.csv");
    std::fs::write(
        &path,
        "untreated,treated,third\n10.1,12.0,9.0\n9.8,12.4,9.5\n10.4,11.7,9.2\n10.0,12.2,8.8\n9.7,12.1,9.1\n",
    )
    .unwrap();
    path
}

#[test]
fn variance_and_proportion_tests_run_from_the_command_line() {
    let dir = scratch("vartest");
    let data = groups_file(&dir);
    let file = data.to_str().unwrap();
    let (ok, out, err) =
        argos(&["analyze", "vartest", file, "--y", "untreated", "--variance", "0.1", "--levels", "95"]);
    assert!(ok, "{err}");
    assert!(out.contains("One-sample test for variance") && out.contains("NOT significantly different"), "{out}");
    let (ok, out, err) = argos(&["analyze", "vartest", file, "--y", "untreated,treated", "--tail", "upper"]);
    assert!(ok, "{err}");
    assert!(
        out.contains("Two-sample test for variance") && out.contains("Alternative Hypothesis: Variance1/Variance2 > 1"),
        "{out}"
    );
    let (ok, _, err) = argos(&["analyze", "vartest", file, "--y", "untreated", "--ratio", "1"]);
    assert!(!ok && err.contains("exactly two columns"), "{err}");

    let (ok, out, err) = argos(&["analyze", "proptest", file, "--successes", "7", "--size", "10", "--exact"]);
    assert!(ok, "{err}");
    assert!(out.contains("One-sample proportion test") && out.contains("Null Hypothesis: Proportion = 0.5"), "{out}");
    let (ok, out, err) =
        argos(&["analyze", "proptest", file, "--successes", "15,9", "--size", "40,35", "--levels", "90,95"]);
    assert!(ok, "{err}");
    assert!(out.contains("Two-sample proportion test") && out.contains("Proportion1 - Proportion2"), "{out}");
    let (ok, _, err) = argos(&["analyze", "proptest", file, "--successes", "11", "--size", "10"]);
    assert!(!ok && err.contains("no more successes"), "{err}");
    let (ok, _, err) = argos(&["analyze", "proptest", file, "--successes", "1,2,3", "--size", "10,10,10"]);
    assert!(!ok && err.contains("one --successes"), "{err}");

    // T267: Poisson rate tests from counts.
    let (ok, out, err) =
        argos(&["analyze", "poissontest", file, "--total", "12", "--size", "5", "--exposure", "2", "--rate", "0.8"]);
    assert!(ok, "{err}");
    assert!(out.contains("One-sample Poisson rate test") && out.contains("Null Hypothesis: Rate = 0.8"), "{out}");
    let (ok, out, err) =
        argos(&["analyze", "poissontest", file, "--total", "20,8", "--size", "10,8", "--levels", "95"]);
    assert!(ok, "{err}");
    assert!(out.contains("Two-sample Poisson rate test") && out.contains("Rate1 - Rate2"), "{out}");
    let (ok, _, err) = argos(&["analyze", "poissontest", file, "--total", "3", "--size", "0"]);
    assert!(!ok && err.contains("sample sizes above 0"), "{err}");
}

#[test]
fn ttest_anova_normality_and_histogram_run_from_the_command_line() {
    let dir = scratch("stats");
    let data = groups_file(&dir);
    let file = data.to_str().unwrap();
    let (ok, out, err) = argos(&["analyze", "ttest", file, "--y", "untreated,treated", "--unequal", "--tail", "lower"]);
    assert!(ok, "{err}");
    assert!(out.contains("untreated vs treated") && out.contains("Welch") && out.contains("rejected"), "{out}");
    let (ok, out, err) = argos(&["analyze", "ttest", file, "--y", "untreated", "--test", "one-sample", "--mean", "10"]);
    assert!(ok, "{err}");
    assert!(out.contains("one-sample t-test"), "{out}");
    let (ok, _, err) = argos(&["analyze", "ttest", file, "--y", "untreated", "--test", "paired"]);
    assert!(!ok && err.contains("exactly two columns"), "{err}");

    let project = dir.join("stats.argos");
    let (ok, out, err) = argos(&[
        "analyze",
        "anova",
        file,
        "--y",
        "untreated,treated,third",
        "--comparison",
        "tukey",
        "--save",
        project.to_str().unwrap(),
    ]);
    assert!(ok, "{err}");
    assert!(out.contains("Model") && out.contains("Tukey means comparison") && out.contains("ANOVA1"), "{out}");

    let (ok, out, err) =
        argos(&["analyze", "anova", file, "--y", "untreated,treated,third", "--comparison", "holm-bonferroni"]);
    assert!(ok, "{err}");
    assert!(out.contains("Bonferroni-Holm means comparison") && out.contains("sorted by p-value"), "{out}");

    let (ok, out, err) = argos(&["analyze", "normality", file, "--y", "untreated,treated"]);
    assert!(ok, "{err}");
    assert!(out.contains("Shapiro-Wilk W"), "{out}");

    // T279: the stem-and-leaf display, its leaf unit in the notes; a bad unit is refused.
    let (ok, out, err) = argos(&["analyze", "stemleaf", file, "--y", "untreated", "--leaf-unit", "0.1", "--split"]);
    assert!(ok, "{err}");
    assert!(out.contains("leaf unit 0.1") && out.contains("StemLeaf"), "{out}");
    let (ok, _, err) = argos(&["analyze", "stemleaf", file, "--y", "untreated", "--leaf-unit=-1"]);
    assert!(!ok && err.contains("leaf unit"), "{err}");

    let (ok, out, err) = argos(&[
        "analyze",
        "histogram",
        file,
        "--y",
        "untreated",
        "--bin-size",
        "0.5",
        "--min",
        "9.5",
        "--max",
        "10.5",
        "--save",
        project.to_str().unwrap(),
    ]);
    assert!(ok, "{err}");
    assert!(out.contains("Histogram1") && out.contains("graph Graph1"), "{out}");
    let (ok, info, err) = argos(&["info", project.to_str().unwrap()]);
    assert!(ok, "{err}");
    assert!(info.contains("Graph1"), "{info}");
}

#[test]
fn stats_can_add_the_other_quantities_and_the_confidence_limits() {
    let dir = scratch("stats-all");
    let data = groups_file(&dir);
    let file = data.to_str().unwrap();
    let (ok, out, err) = argos(&["analyze", "stats", file, "--y", "untreated"]);
    assert!(ok, "{err}");
    assert!(out.contains("Median") && !out.contains("Variance") && !out.contains("CL of Mean"), "{out}");
    let (ok, out, err) = argos(&["analyze", "stats", file, "--y", "untreated", "--all", "--level", "0.9"]);
    assert!(ok, "{err}");
    for word in ["IQR", "Variance", "Skewness", "Kurtosis", "CV", "Lower 90% CL of Mean", "Upper 90% CL of Mean"] {
        assert!(out.contains(word), "{word} missing in {out}");
    }
    let (ok, out, err) = argos(&["analyze", "stats", file, "--y", "untreated", "--add", "variance,limits"]);
    assert!(ok, "{err}");
    assert!(out.contains("Variance") && out.contains("Lower 95% CL of Mean") && !out.contains("IQR"), "{out}");
    let (ok, _, err) = argos(&["analyze", "stats", file, "--y", "untreated", "--add", "bogus"]);
    assert!(!ok && err.contains("unknown quantity"), "{err}");
}

#[test]
fn outlier_row_and_more_rank_tests_run_from_the_command_line() {
    let dir = scratch("breadth");
    let path = dir.join("breadth.csv");
    // The three Origin reference samples with nine numbers each.
    std::fs::write(
        &path,
        "a,b,c\n1.1,2.2,3.3\n2.3,3.1,1.1\n2.3,4.0,5.0\n4.0,4.0,2.2\n5.5,8.8,8.0\n6.1,10.5,7.5\n7.2,11.0,1.0\n7.2,12.5,9.1\n9.9,12.9,4.4\n",
    )
    .unwrap();
    let file = path.to_str().unwrap();

    // Origin sign2: eight differing pairs, all with the first smaller, exact two-sided p = 0.0078125.
    let (ok, out, err) = argos(&["analyze", "sign", file, "--y", "a,b"]);
    assert!(ok, "{err}");
    assert!(out.contains("a vs b") && out.contains("0.0078125") && out.contains("SignTest1"), "{out}");
    // Two-sample KS of nine numbers against nine: D = 4/9, exact p (checked against Origin on other samples
    // in the calc crate, not on these).
    let (ok, out, err) = argos(&["analyze", "ks2", file, "--y", "a,b"]);
    assert!(ok, "{err}");
    assert!(out.contains("0.444444") && out.contains("0.942809") && out.contains("exact p"), "{out}");
    let (ok, out, err) = argos(&["analyze", "ks2", file, "--y", "a,b", "--tail", "upper"]);
    assert!(ok, "{err}");
    assert!(out.contains("upper-tailed"), "{out}");
    // Origin mediantest: chi-square 1.18681, 2 df, p 0.552442.
    let (ok, out, err) = argos(&["analyze", "mediantest", file, "--y", "a,b,c"]);
    assert!(ok, "{err}");
    assert!(out.contains("chi-square(2) = 1.187") && out.contains("p = 0.5524"), "{out}");
    // Origin friedman: chi-square 7.38889, 2 df, p 0.0248613.
    let (ok, out, err) = argos(&["analyze", "friedman", file, "--y", "a,b,c"]);
    assert!(ok, "{err}");
    assert!(out.contains("chi-square(2) = 7.389") && out.contains("p = 0.02486"), "{out}");
    let (ok, _, err) = argos(&["analyze", "sign", file, "--y", "a,b,c"]);
    assert!(!ok && err.contains("exactly two columns"), "{err}");

    // Origin grubbs on a: G = 1.68403, critical value 2.21499, no outlier. Origin qtest: Q = 0.30682, 0.493.
    let (ok, out, err) = argos(&["analyze", "grubbs", file, "--y", "a"]);
    assert!(ok, "{err}");
    assert!(out.contains("1.684") && out.contains("no significant outlier"), "{out}");
    let (ok, out, err) = argos(&["analyze", "dixon", file, "--y", "a"]);
    assert!(ok, "{err}");
    assert!(out.contains("0.3068") && out.contains("0.493") && out.contains("no significant outlier"), "{out}");
    let (ok, _, err) = argos(&["analyze", "dixon", file, "--y", "a", "--alpha", "0.2"]);
    assert!(!ok && err.contains("0.1, 0.05 and 0.01"), "{err}");

    // Statistics on rows: columns behind the last chosen one, saved in a project.
    let project = dir.join("rows.argos");
    let (ok, out, err) =
        argos(&["analyze", "rowstats", file, "--y", "a,b,c", "--add", "n,sum", "--save", project.to_str().unwrap()]);
    assert!(ok, "{err}");
    assert!(out.contains("Mean") && out.contains("Number of Points"), "{out}");
    let (ok, info, err) = argos(&["info", project.to_str().unwrap()]);
    assert!(ok, "{err}");
    assert!(info.contains("Standard Deviation") && info.contains("Sum"), "{info}");
    let (ok, _, err) = argos(&["analyze", "rowstats", file, "--y", "a,b", "--add", "bogus"]);
    assert!(!ok && err.contains("unknown quantity"), "{err}");
}

/// The unbalanced two-way design of the Origin reference runs (cells of 3, 2, 4, 1, 3, 2 numbers), with the
/// level of factor A as text.
fn design_file(dir: &Path) -> PathBuf {
    let a = [1, 2, 2, 2, 1, 1, 1, 1, 2, 2, 2, 1, 1, 1, 1];
    let b = [1, 3, 2, 1, 3, 3, 2, 1, 3, 2, 2, 3, 3, 2, 1];
    let y = [
        14.214, 14.2532, 16.6664, 16.5478, 12.8569, 12.067, 14.8418, 14.8812, 13.4589, 15.412, 17.199, 14.2347,
        11.9925, 13.4436, 14.5733,
    ];
    let mut text = String::from("dose,batch,response\n");
    for i in 0..15 {
        text.push_str(&format!("{},{},{}\n", if a[i] == 1 { "low" } else { "high" }, b[i], y[i]));
    }
    let path = dir.join("design.csv");
    std::fs::write(&path, text).unwrap();
    path
}

#[test]
fn anova2_runs_on_indexed_and_raw_data_and_reports_origins_sums_of_squares() {
    let dir = scratch("anova2");
    let data = design_file(&dir);
    let file = data.to_str().unwrap();
    let export = dir.join("anova2.csv");
    let (ok, out, err) = argos(&[
        "analyze",
        "anova2",
        file,
        "--y",
        "dose,batch,response",
        "--comparison",
        "bonferroni",
        "--export",
        export.to_str().unwrap(),
    ]);
    assert!(ok, "{err}");
    // Origin's type III sums of squares for this unbalanced design: 9.7878 for A, 13.6434 for B.
    assert!(
        out.contains("dose*batch") && out.contains("Model") && out.contains("9.7878") && out.contains("13.6434"),
        "{out}"
    );
    assert!(
        out.contains("Bonferroni means comparison") && out.contains("type III") && out.contains("ANOVA2Way1"),
        "{out}"
    );
    let exported = std::fs::read_to_string(&export).unwrap();
    assert!(exported.contains("Sum of Squares") && exported.contains("dose: low"), "{exported}");

    let (ok, out, err) =
        argos(&["analyze", "anova2", file, "--y", "dose,batch,response", "--no-interaction", "--comparison", "none"]);
    assert!(ok, "{err}");
    assert!(!out.contains("dose*batch") && out.contains("9.74949"), "{out}");

    // Raw layout: one column per cell of a balanced 2 x 2 design.
    let raw = dir.join("raw.csv");
    std::fs::write(&raw, "xu,xv,yu,yv\n1,4,3,8\n2,5,5,9\n").unwrap();
    let (ok, out, err) = argos(&[
        "analyze",
        "anova2",
        raw.to_str().unwrap(),
        "--raw",
        "--y",
        "xu,xv,yu,yv",
        "--levels-a",
        "x,x,y,y",
        "--levels-b",
        "u,v,u,v",
    ]);
    assert!(ok, "{err}");
    assert!(out.contains("Factor A*Factor B"), "{out}");

    // Wrong number of columns, and levels that do not match the columns.
    let (ok, _, err) = argos(&["analyze", "anova2", file, "--y", "dose,response"]);
    assert!(!ok && err.contains("FACTOR_A,FACTOR_B,DATA"), "{err}");
    let (ok, _, err) = argos(&[
        "analyze",
        "anova2",
        raw.to_str().unwrap(),
        "--raw",
        "--y",
        "xu,xv",
        "--levels-a",
        "x",
        "--levels-b",
        "u,v",
    ]);
    assert!(!ok && err.contains("one level of factor A"), "{err}");
}

/// T791: indexed input and Dunn's and Nemenyi comparisons. The mileage table and its chi-square 12.59645, p 0.0056 are
/// those of OriginLab's tutorial "Non-parametric Statistics Overview".
#[test]
fn the_rank_tests_take_indexed_data_and_compare_pairs() {
    let dir = scratch("rank-comparisons");
    let groups: [(&str, &[f64]); 4] = [
        ("GMC", &[26.1, 28.4, 24.3, 26.2, 27.8, 30.6, 28.1]),
        ("Infiniti", &[32.2, 34.3, 29.5, 35.6, 32.5, 30.2]),
        ("Saab", &[24.5, 23.5, 26.4, 27.1, 29.9]),
        ("Kia", &[28.4, 34.2, 29.5, 32.2]),
    ];
    let mut text = String::from("maker,mpg\n");
    for (name, values) in groups {
        for v in values {
            text.push_str(&format!("{name},{v}\n"));
        }
    }
    let path = dir.join("cars.csv");
    std::fs::write(&path, text).unwrap();
    let file = path.to_str().unwrap();

    let (ok, out, err) =
        argos(&["analyze", "kruskal", file, "--indexed", "--y", "maker,mpg", "--dunn", "--adjust", "holm"]);
    assert!(ok, "{err}");
    assert!(out.contains("chi-square(3) = 12.6") && out.contains("p = 0.005596"), "{out}");
    assert!(out.contains("Dunn's test of the 6 pairs (p-values adjusted by Holm)"), "{out}");
    // Infiniti minus GMC: mean rank difference 10.05, Holm p 0.02688.
    assert!(out.contains("Infiniti GMC: mean rank difference 10.05, p = 0.02688, significant"), "{out}");
    let figure = dir.join("pairs.svg");
    let plot = ["--comparison-plot", figure.to_str().unwrap()];
    let args = ["analyze", "kruskal", file, "--indexed", "--y", "maker,mpg", "--dunn", plot[0], plot[1]];
    let (ok, _, err) = argos(&args);
    assert!(ok, "{err}");
    assert!(std::fs::read_to_string(&figure).unwrap().contains("Infiniti"));
    let (ok, _, err) = argos(&["analyze", "kruskal", file, "--indexed", "--y", "maker,mpg", plot[0], plot[1]]);
    assert!(!ok && err.contains("--dunn"), "{err}");
    let (ok, out, err) = argos(&["analyze", "mediantest", file, "--indexed", "--y", "maker,mpg", "--dunn"]);
    assert!(ok, "{err}");
    assert!(out.contains("adjusted by Bonferroni") && out.contains("p = 0.03226"), "{out}");
    let (ok, _, err) = argos(&["analyze", "mannwhitney", file, "--indexed", "--y", "maker,mpg"]);
    assert!(!ok && err.contains("exactly two groups") && err.contains("has 4"), "{err}");
    let (ok, _, err) = argos(&["analyze", "kruskal", file, "--indexed", "--y", "maker,mpg", "--adjust", "holm"]);
    assert!(!ok && err.contains("--dunn"), "{err}");
    let (ok, _, err) = argos(&["analyze", "kruskal", file, "--y", "mpg,mpg", "--comparison-alpha", "0.1"]);
    assert!(!ok && err.contains("--dunn"), "{err}");

    let mut text = String::from("drug,score,who\n");
    let blocks = [[31, 27, 24], [31, 28, 18], [45, 29, 46], [21, 18, 48], [42, 36, 24], [32, 17, 40], [29, 29, 29]];
    for (who, row) in blocks.iter().enumerate() {
        for (drug, score) in ["a", "b", "c"].iter().zip(row) {
            text.push_str(&format!("{drug},{score},s{who}\n"));
        }
    }
    let path = dir.join("blocks.csv");
    std::fs::write(&path, &text).unwrap();
    let file = path.to_str().unwrap();
    let args = ["analyze", "friedman", file, "--indexed", "--y", "drug,score,who", "--nemenyi", "--dunn"];
    let (ok, out, err) = argos(&args);
    assert!(ok, "{err}");
    assert!(out.contains("in 7 blocks") && out.contains("Nemenyi test of the 3 pairs"), "{out}");
    assert!(out.contains("Dunn's test of the 3 pairs"), "{out}");
    std::fs::write(&path, format!("{text}a,1,extra\n")).unwrap();
    let (ok, _, err) = argos(&args);
    assert!(!ok && err.contains("balanced") && err.contains("subject extra has no number for b"), "{err}");
    // One subject on two rows: what is missing is a second subject, not a second row.
    std::fs::write(&path, "drug,score,who\na,1,p\nb,2,p\n").unwrap();
    let (ok, _, err) = argos(&args);
    assert!(!ok && err.contains("needs at least two subjects"), "{err}");
}

#[test]
fn rank_tests_and_correlation_run_from_the_command_line() {
    let dir = scratch("ranks");
    let path = dir.join("ranks.csv");
    // Columns of 9, 7 and 11 numbers with ties (the Origin reference samples); the shorter ones end early.
    std::fs::write(
        &path,
        "a,b,c\n1.1,2.2,3.3\n2.3,3.1,1.1\n2.3,4.0,5.0\n4.0,4.0,2.2\n5.5,8.8,8.0\n6.1,10.5,7.5\n7.2,11.0,1.0\n7.2,,9.1\n9.9,,4.4\n,,6.0\n,,12.5\n",
    )
    .unwrap();
    let file = path.to_str().unwrap();

    let (ok, out, err) = argos(&["analyze", "mannwhitney", file, "--y", "a,b", "--exact"]);
    assert!(ok, "{err}");
    // U = 26, exact p = 0.586189, asymptotic p = 0.594998 (Origin: 0.58618881 and 0.59499846).
    assert!(
        out.contains("a vs b") && out.contains("26") && out.contains("0.586189") && out.contains("0.594998"),
        "{out}"
    );
    assert!(out.contains("MannWhitney1"), "{out}");
    let (ok, _, err) = argos(&["analyze", "mannwhitney", file, "--y", "a,b,c"]);
    assert!(!ok && err.contains("exactly two columns"), "{err}");

    let (ok, out, err) = argos(&["analyze", "signrank", file, "--y", "a", "--median", "3"]);
    assert!(ok, "{err}");
    // T+ = 38, exact p = 0.0664062, asymptotic p = 0.0750477.
    assert!(out.contains("38") && out.contains("0.0664062") && out.contains("0.0750477"), "{out}");
    let (ok, out, err) = argos(&["analyze", "signrank", file, "--y", "a,b", "--test", "paired", "--tail", "lower"]);
    assert!(ok, "{err}");
    assert!(out.contains("Wilcoxon signed rank test") && out.contains("a vs b"), "{out}");

    let (ok, out, err) = argos(&["analyze", "kruskal", file, "--y", "a,b,c"]);
    assert!(ok, "{err}");
    // chi-square = 0.2929 with 2 degrees of freedom, p = 0.8638 (Origin: 0.29286571 and 0.86378374).
    assert!(
        out.contains("chi-square(2) = 0.2929") && out.contains("p = 0.8638") && out.contains("KruskalWallis1"),
        "{out}"
    );

    let (ok, out, err) = argos(&["analyze", "corr", file, "--y", "a,b,c", "--spearman", "--kendall"]);
    assert!(ok, "{err}");
    assert!(
        out.contains("a vs b")
            && out.contains("Pearson r")
            && out.contains("Kendall tau")
            && out.contains("Correlation1"),
        "{out}"
    );
    let (ok, out, err) = argos(&["analyze", "corr", file, "--y", "a,b", "--listwise", "--no-pearson", "--spearman"]);
    assert!(ok, "{err}");
    assert!(out.contains("listwise") && !out.contains("Pearson"), "{out}");
    let (ok, _, err) = argos(&["analyze", "corr", file, "--y", "a"]);
    assert!(!ok && err.contains("at least two columns"), "{err}");
    let (ok, _, err) = argos(&["analyze", "corr", file, "--y", "a,b", "--no-pearson"]);
    assert!(!ok && err.contains("at least one of Pearson"), "{err}");
}

/// Distribution fit and probability plots (spec `statistics.md` section 16). The numbers of the calc crate are
/// checked against scipy in `crates/calc/tests/it/scipy_stats_dist.rs`; here the wiring.
#[test]
fn distribution_fit_and_probability_plots_run_from_the_command_line() {
    let dir = scratch("distfit");
    let path = dir.join("sample.csv");
    std::fs::write(&path, "x\n1.2\n2.3\n2.9\n3.1\n4.4\n5.0\n6.8\n7.7\n9.1\n12.5\n").unwrap();
    let file = path.to_str().unwrap();

    let (ok, out, err) = argos(&["analyze", "distfit", file, "--y", "x"]);
    assert!(ok, "{err}");
    for name in ["Normal", "Lognormal", "Exponential", "Gamma", "Weibull", "Estimate", "Lower 95%", "Scale alpha"] {
        assert!(out.contains(name), "{name}: {out}");
    }
    // the tests of Origin's Distribution Fit and Argos's own criteria
    for name in ["K-S test", "K-S modified test", "A-D test", "log-likelihood", "AIC", "BIC"] {
        assert!(out.contains(name), "{name}: {out}");
    }
    assert!(out.contains("DistFit1") && out.contains("lowest AIC"), "{out}");
    assert!(out.contains("SD of Estimate"), "{out}");
    // every test has a p-value, a bound where the table of critical values ends, and a decision
    for text in ["K-S modified test 0.1", "(p >0.15, Can't reject Normal)", "(p >0.25, Can't reject Gamma)"] {
        assert!(out.contains(text), "{text}: {out}");
    }
    for text in ["(p >0.1, Can't reject Weibull)", "(p >=0.25, Can't reject Weibull)"] {
        assert!(out.contains(text), "{text}: {out}");
    }
    assert!(!out.contains("(p --"), "{out}");
    let (ok, out, err) = argos(&["analyze", "distfit", file, "--y", "x", "--family", "gamma,weibull"]);
    assert!(ok, "{err}");
    assert!(out.contains("Gamma") && out.contains("Weibull") && !out.contains("Lognormal"), "{out}");

    let project = dir.join("pp.argos");
    let (ok, out, err) = argos(&["analyze", "probplot", file, "--y", "x", "--save", project.to_str().unwrap()]);
    assert!(ok, "{err}");
    assert!(out.contains("Probability plot") && out.contains("ProbPlot1"), "{out}");
    let (ok, info, err) = argos(&["info", project.to_str().unwrap()]);
    assert!(ok, "{err}");
    assert!(info.contains("Data (ordered)") && info.contains("Percent"), "{info}");
    let (ok, out, err) = argos(&["analyze", "qqplot", file, "--y", "x", "--family", "weibull", "--no-graph"]);
    assert!(ok, "{err}");
    assert!(out.contains("Q-Q plot") && out.contains("Slope"), "{out}");
    // Origin refuses the run when a chosen family cannot take the data; the message names the option that leaves
    // the family out, not a list of the app
    let neg = dir.join("neg.csv");
    std::fs::write(&neg, "x\n-1.2\n2.3\n2.9\n3.1\n4.4\n").unwrap();
    let (ok, _, err) = argos(&["analyze", "distfit", neg.to_str().unwrap(), "--y", "x"]);
    assert!(!ok && err.contains("Lognormal") && !err.contains("clear it"), "{err}");
    let (ok, _, err) = argos(&["analyze", "distfit", neg.to_str().unwrap(), "--y", "x", "--family", "normal"]);
    assert!(ok, "{err}");
    let (ok, _, err) = argos(&["analyze", "qqplot", file, "--y", "x", "--family", "bogus"]);
    assert!(!ok && err.contains("bogus"), "{err}");
}

/// T838: `analyze distfit --family binomial,poisson --sample-size N` fits the discrete families of counts; mixing the
/// continuous and the discrete families is refused; the sample size is at least 1. The numbers are those of the calc
/// crate's tests (`crates/calc/tests/it/distfit_discrete.rs`, scipy references).
#[test]
fn distribution_fit_discrete_families_from_the_command_line() {
    let dir = scratch("distfit-discrete");
    let path = dir.join("counts.csv");
    // data A of the reference: ten counts out of N = 10 (Binomial p = 0.4; Poisson lambda = 4 would be the mean)
    std::fs::write(&path, "t,k\n1,3\n2,5\n3,2\n4,4\n5,6\n6,3\n7,4\n8,5\n9,2\n10,6\n").unwrap();
    let file = path.to_str().unwrap();
    let (ok, out, err) =
        argos(&["analyze", "distfit", file, "--y", "k", "--family", "binomial,poisson", "--sample-size", "10"]);
    assert!(ok, "{err}");
    for text in
        ["Binomial", "Poisson", "Probability p", "Mean lambda", "Goodness-of-fit tests are not made", "Estimate"]
    {
        assert!(out.contains(text), "{text}: {out}");
    }
    assert!(!out.contains("K-S test") && !out.contains("A-D test"), "{out}");
    assert!(out.contains("descriptive statistics") && out.contains("interquartile range"), "{out}");
    let (ok, out, err) = argos(&["analyze", "distfit", file, "--y", "k", "--family", "poisson"]);
    assert!(ok, "{err}");
    assert!(out.contains("Poisson") && !out.contains("Binomial"), "{out}");
    let (ok, _, err) = argos(&["analyze", "distfit", file, "--y", "k", "--family", "normal,poisson"]);
    assert!(!ok && err.contains("mixes continuous and discrete"), "{err}");
    let (ok, _, err) = argos(&["analyze", "distfit", file, "--y", "k", "--family", "binomial", "--sample-size", "0"]);
    assert!(!ok && err.contains("--sample-size"), "{err}");
    let (ok, _, err) = argos(&["analyze", "distfit", file, "--y", "k", "--family", "binomial", "--sample-size", "3"]);
    assert!(!ok && err.contains("above the sample size 3"), "{err}");
}

fn dunnett_groups_file(dir: &Path) -> PathBuf {
    let g = [
        [24.0, 26.5, 23.1, 25.9, 27.2, 25.0],
        [28.1, 30.2, 27.7, 29.9, 31.0, 28.4],
        [24.5, 25.0, 26.1, 23.8, 25.5, 27.0],
        [33.0, 31.5, 34.2, 32.2, 30.9, 33.3],
    ];
    let mut text = String::from("ctrl,drugA,drugB,drugC\n");
    for (((a, b), c), d) in g[0].iter().zip(&g[1]).zip(&g[2]).zip(&g[3]) {
        text.push_str(&format!("{a},{b},{c},{d}\n"));
    }
    let path = dir.join("groups.csv");
    std::fs::write(&path, text).unwrap();
    path
}

#[test]
fn anova_with_dunnett_comparison() {
    let dir = scratch("holm-dunnett");
    let data = dunnett_groups_file(&dir);
    let file = data.to_str().unwrap();
    let (ok, out, err) = argos(&["analyze", "anova", file, "--y", "A,B,C,D", "--comparison", "dunnett"]);
    assert!(ok, "{err}");
    assert!(out.contains("Dunnett means comparison") && out.contains("against the control ctrl"), "{out}");
    assert!(out.contains("drugC - ctrl") && !out.contains("drugB - drugA"), "{out}");
    let (ok, out, err) =
        argos(&["analyze", "anova", file, "--y", "A,B,C,D", "--comparison", "dunnett", "--control", "4"]);
    assert!(ok, "{err}");
    assert!(out.contains("ctrl - drugC") && out.contains("against the control drugC"), "{out}");
    let (ok, _, err) =
        argos(&["analyze", "anova", file, "--y", "A,B,C,D", "--comparison", "dunnett", "--control", "9"]);
    assert!(!ok && err.contains("control"), "{err}");
    let (ok, _, err) =
        argos(&["analyze", "anova", file, "--y", "A,B,C,D", "--comparison", "dunnett", "--control", "0"]);
    assert!(!ok && err.contains("from 1"), "{err}");
}

/// T840: the means plot and the grouping letters of the three-way and repeated measures ANOVA, and the refusals.
#[test]
fn means_plots_and_letters_of_the_three_way_and_repeated_measures_from_the_command_line() {
    let dir = scratch("means-plot");
    // The 24 rows of the three-way ANOVA test (crates/core/src/analysis/anova3.rs).
    let rows = [
        (1, 1, 1, 15.814),
        (1, 2, 2, 15.4569),
        (2, 1, 2, 17.6589),
        (2, 3, 1, 16.2762),
        (1, 2, 1, 14.8436),
        (1, 3, 2, 15.9664),
        (2, 2, 2, 20.2379),
        (1, 1, 1, 16.4812),
        (1, 3, 1, 14.5347),
        (2, 1, 2, 17.82),
        (2, 3, 2, 15.9952),
        (1, 2, 1, 13.867),
        (2, 1, 1, 17.812),
        (2, 2, 2, 20.4605),
        (1, 1, 2, 17.4733),
        (1, 3, 1, 15.7478),
        (2, 2, 1, 16.2572),
        (2, 3, 2, 15.4057),
        (1, 2, 2, 14.5925),
        (2, 1, 1, 16.4532),
        (2, 3, 1, 17.6181),
        (1, 1, 2, 16.3418),
        (1, 3, 2, 16.499),
        (2, 2, 1, 17.66),
    ];
    let mut text = "A,B,C,Y\n".to_string();
    for (a, b, c, y) in rows {
        text += &format!("L{a},L{b},L{c},{y}\n");
    }
    let path = dir.join("three.csv");
    std::fs::write(&path, text).unwrap();
    let file = path.to_str().unwrap();
    let export = dir.join("three-report.csv");
    let (ok, out, err) = argos(&[
        "analyze",
        "anova3",
        file,
        "--y",
        "A,B,C,Y",
        "--means-plot",
        "se",
        "--letters",
        "--export",
        export.to_str().unwrap(),
    ]);
    assert!(ok, "{err}");
    assert!(out.contains("Grouping Letters (Tukey): A (Tukey"), "{out}");
    let sheet = std::fs::read_to_string(&export).unwrap();
    for block in ["Means Plot (SE as Error): A*B*C", "Grouping Letters (Tukey): A*B"] {
        assert!(sheet.contains(block), "{block} is not in the report");
    }
    // Repeated measures: the one-way design takes SE; SD is refused with a clear message.
    let rm_path = dir.join("rm.csv");
    let mut rm = "level,Y,subject\n".to_string();
    let data = [
        [22.5244, 23.5244, 24.5244, 25.5244],
        [18.138, 19.677, 22.5219, 24.6265],
        [17.0564, 21.0059, 19.8137, 22.3672],
        [23.5919, 22.9043, 26.4075, 24.4996],
        [19.4001, 19.1614, 18.8032, 21.3784],
        [20.3396, 22.2064, 23.9391, 25.4933],
        [21.2722, 21.8676, 23.4055, 25.5475],
        [15.6833, 19.3813, 19.8708, 19.163],
    ];
    for (s, row) in data.iter().enumerate() {
        for (l, v) in row.iter().enumerate() {
            rm += &format!("L{l},{v},S{s}\n");
        }
    }
    std::fs::write(&rm_path, rm).unwrap();
    let rm_file = rm_path.to_str().unwrap();
    let rm_export = dir.join("rm-report.csv");
    let (ok, out, err) = argos(&[
        "analyze",
        "rmanova",
        rm_file,
        "--y",
        "level,Y,subject",
        "--means-plot",
        "se",
        "--letters",
        "--export",
        rm_export.to_str().unwrap(),
    ]);
    assert!(ok, "{err}");
    assert!(out.contains("Grouping Letters (Tukey)"), "{out}");
    assert!(std::fs::read_to_string(&rm_export).unwrap().contains("Means Plot (SE as Error): level"));
    let (ok, _, err) = argos(&["analyze", "rmanova", rm_file, "--y", "level,Y,subject", "--means-plot", "sd"]);
    assert!(!ok && err.contains("standard error as error bar only"), "{err}");
}

/// T840: the means plot graphs are saved in the project and come back with their axes, ticks and legend.
#[test]
fn means_plot_graphs_survive_a_save_and_a_load() {
    let dir = scratch("means-save");
    let mut text = "Group,Y\n".to_string();
    for (g, values) in [("oak", [4.1, 5.3, 3.8]), ("ash", [7.4, 9.9, 8.8]), ("elm", [5.0, 5.4, 5.1])] {
        for v in values {
            text += &format!("{g},{v}\n");
        }
    }
    let data = dir.join("groups.csv");
    std::fs::write(&data, text).unwrap();
    let project = dir.join("means.argos");
    let (ok, _, err) = argos(&[
        "analyze",
        "anova",
        data.to_str().unwrap(),
        "--indexed",
        "--y",
        "Group,Y",
        "--means-plot",
        "sd,se",
        "--save",
        project.to_str().unwrap(),
    ]);
    assert!(ok, "{err}");
    let p = argos_io::project_file::load(&project).unwrap();
    let graph = |name: &str| {
        p.graphs().find(|g| g.long_name == name).unwrap_or_else(|| panic!("no graph {name} after the load")).clone()
    };
    let se = graph("Means Plot (SE as Error): Factor");
    let sd = graph("Means Plot (SD as Error): Factor");
    // Means, standard deviations and standard errors with numpy (ddof=1).
    let means = [4.4, 8.7, 5.166666666666667];
    let deviations = [0.7937253933193772, 1.252996408614167, 0.20816659994661343];
    for (g, divisor) in [(&se, 3f64.sqrt()), (&sd, 1.0)] {
        let layer = &g.layers[0];
        let plot = &layer.plots[0];
        assert_eq!(plot.kind, argos_core::graph::PlotKind::LineSymbol);
        let numbers = |id| p.column(id).expect("the plotted column").numeric().unwrap()[..3].to_vec();
        for (got, want) in numbers(plot.y).iter().zip(means) {
            assert!((got - want).abs() < 1e-12, "mean {got} {want}");
        }
        for (got, sd) in numbers(plot.y_error.expect("the error bars are kept")).iter().zip(deviations) {
            assert!((got - sd / divisor).abs() < 1e-12, "error bar {got}, SD {sd} / {divisor}");
        }
        assert_eq!((layer.x_axis.title.as_deref(), layer.y_axis.title.as_deref()), (Some("Factor"), Some("Mean")));
        assert_eq!((layer.x_axis.min, layer.x_axis.max), (Some(0.5), Some(3.5)));
        let ticks: Vec<&str> = layer.x_axis.special_ticks.iter().map(|t| t.label.as_str()).collect();
        assert_eq!(ticks, ["oak", "ash", "elm"]);
        assert!(!layer.legend.visible, "one line: no legend");
        assert_eq!(layer.plots.len(), 1);
    }
}

/// T773: indexed input, the added tables and Welch's ANOVA; the numbers of `crates/calc/tests/it/anova_variance_reference.rs`.
#[test]
fn anova_with_a_factor_column_equal_variance_tests_power_and_welchs_test() {
    let dir = scratch("anova-extras");
    let groups: [(&str, &[f64]); 4] = [
        ("oak", &[4.1, 5.3, 3.8, 4.9, 6.2]),
        ("ash", &[7.4, 9.9, 4.2, 12.1, 8.8, 6.0, 10.7]),
        ("elm", &[5.0, 5.4, 5.1]),
        ("fir", &[2.2, 8.9, 14.3, 6.6, 0.7, 11.8, 3.9, 9.5]),
    ];
    let mut text = "tree,height\n".to_string();
    for (name, values) in groups {
        for v in values {
            text += &format!("{name},{v}\n");
        }
    }
    let path = dir.join("trees.csv");
    std::fs::write(&path, text).unwrap();
    let file = path.to_str().unwrap();
    let run = |more: &[&str]| argos(&[&["analyze", "anova", file, "--y", "tree,height", "--indexed"], more].concat());
    let export = dir.join("report.csv");
    let all =
        ["--levene", "--levene-squared", "--brown-forsythe", "--effect-size", "--power", "--power-sizes", "50,100"];
    let (ok, out, err) = run(&[&all[..], &["--export", export.to_str().unwrap()]].concat());
    assert!(ok, "{err}");
    for part in [
        "ash - oak: difference 3.583",
        "Levene's Test (Absolute Deviations): F(3, 19) = 5.842",
        "Levene's Test (Squared Deviations): F(3, 19) = 3.656",
        "Brown-Forsythe Test: F(3, 19) = 5.391",
        "omega-squared",
        "Actual Power at the 0.05 level for 23 numbers in all: 0.3195",
        "Hypothetical Power at the 0.05 level for 50 numbers in all: 0.6907",
    ] {
        assert!(out.contains(part), "{part} is not in {out}");
    }
    let sheet = std::fs::read_to_string(&export).unwrap();
    assert!(sheet.contains("Brown-Forsythe Test") && sheet.contains("Cohen's f") && sheet.contains("Sample Size"));
    let (ok, out, err) = run(&["--unequal", "--levene"]);
    assert!(ok, "{err}");
    assert!(out.contains("equal variances not assumed): F(3, 9.548) = 3.457") && out.contains("Games-Howell"), "{out}");
    let (ok, out, _) = run(&["--unequal", "--comparison", "none"]);
    assert!(ok && !out.contains("Games-Howell"), "{out}");
    // T833: the grouping letters table of the means comparison; Dunnett gets a note instead.
    let (ok, out, err) = run(&["--letters"]);
    assert!(ok, "{err}");
    assert!(out.contains("Grouping Letters (Tukey, 0.05 level):") && out.contains("ash: mean"), "{out}");
    let (ok, out, err) = run(&["--unequal", "--letters"]);
    assert!(ok && out.contains("Grouping Letters (Games-Howell, 0.05 level):"), "{err} {out}");
    let (ok, out, err) = run(&["--comparison", "dunnett", "--letters"]);
    assert!(
        ok && out.contains("Grouping letters need all pairs of means; Dunnett compares with the control only."),
        "{err} {out}"
    );
    // Dunnett's control is a level, and the plot shows the levels.
    let plot = dir.join("plot.svg");
    let (ok, out, err) =
        run(&["--comparison", "dunnett", "--control", "3", "--comparison-plot", plot.to_str().unwrap()]);
    assert!(ok && out.contains("against the control elm"), "{err} {out}");
    assert!(std::fs::read_to_string(&plot).unwrap().contains(">ash<"));
    // What is refused, and why.
    for (more, why) in [
        (&["--unequal", "--comparison", "tukey"][..], "Games-Howell"),
        (&["--unequal", "--power"], "equal variances"),
        (&["--comparison", "dunnett", "--control", "5"], "number 5, but there are only 4 groups"),
        (&["--x-range", "1:3"], "no X column to limit"),
        (&["--power-sizes", "0"], "must be positive"),
        (&["--levene", "--variance-alpha", "2"], "level"),
    ] {
        let (ok, _, err) = run(more);
        assert!(!ok && err.contains(why), "{more:?}: {err}");
    }
    let (ok, _, err) = argos(&["analyze", "anova", file, "--indexed", "--y", "height"]);
    assert!(!ok && err.contains("FACTOR,DATA"), "{err}");
}

#[test]
fn anova2_adds_the_equal_variance_test_of_its_cells_and_the_powers() {
    let dir = scratch("anova2-extras");
    let data = design_file(&dir);
    let file = data.to_str().unwrap();
    let args = ["analyze", "anova2", file, "--y", "dose,batch,response"];
    let (ok, out, err) = argos(&[&args[..], &["--brown-forsythe", "--effect-size", "--power"]].concat());
    assert!(ok, "{err}");
    // Six cells of 15 numbers.
    assert!(out.contains("Brown-Forsythe Test: F(5, 9)") && out.contains("dose*batch: Actual Power"), "{out}");
    assert!(out.contains("Effect size of batch: eta-squared") && out.contains("for 15 numbers in all"), "{out}");
}

#[test]
fn crosstab_counts_percents_and_tests() {
    let dir = scratch("crosstab");
    let path = dir.join("survey.csv");
    std::fs::write(&path, "treated,better\ntreated,better\ntreated,same\ncontrol,same\ncontrol,same\ncontrol,better\ncontrol,same\ntreated,better\n").unwrap();
    let export = dir.join("crosstab.csv");
    let (ok, out, err) =
        argos(&["analyze", "crosstab", path.to_str().unwrap(), "--y", "A,B", "--export", export.to_str().unwrap()]);
    assert!(ok, "{err}");
    assert!(out.contains("Pearson chi-square(1) = 2") && out.contains("Fisher's exact test"), "{out}");
    assert!(out.contains("Crosstab1"), "{out}");
    let exported = std::fs::read_to_string(&export).unwrap();
    assert!(
        exported.contains("control") && exported.contains("Row %") && exported.contains("Odds Ratio"),
        "{exported}"
    );
    let (ok, _, err) = argos(&["analyze", "crosstab", path.to_str().unwrap(), "--y", "A"]);
    assert!(!ok && err.contains("needs two columns"), "{err}");
    // A third column weights each row (Origin's frequency column; c14: 12 5 / 3 9, N = 29).
    let weighted = dir.join("weighted.csv");
    std::fs::write(&weighted, "a,x,12\na,y,5\nb,x,3\nb,y,9\n").unwrap();
    let (ok, out, err) = argos(&["analyze", "crosstab", weighted.to_str().unwrap(), "--y", "A,B,C"]);
    assert!(ok, "{err}");
    assert!(out.contains("29 rows") && out.contains("weight"), "{out}");
    // --layer: the last --y column is the layer of a Cochran-Mantel-Haenszel analysis (R's Rabbits: 3.9286).
    let rabbits = dir.join("rabbits.csv");
    let rows = [[[0, 6], [0, 5]], [[3, 3], [0, 6]], [[6, 0], [2, 4]], [[5, 1], [6, 0]], [[2, 0], [5, 0]]];
    let mut text = String::new();
    for (k, t) in rows.iter().enumerate() {
        for (i, d) in ["none", "later"].iter().enumerate() {
            for (j, r) in ["cured", "died"].iter().enumerate() {
                text.push_str(&format!("{d},{r},{},p{}\n", t[i][j], k + 1));
            }
        }
    }
    std::fs::write(&rabbits, text).unwrap();
    let (ok, out, err) = argos(&["analyze", "crosstab", rabbits.to_str().unwrap(), "--y", "A,B,C,D", "--layer"]);
    assert!(ok, "{err}");
    assert!(out.contains("Cochran-Mantel-Haenszel over the 5 levels") && out.contains("3.929"), "{out}");
    // A table for each layer and the total.
    // Two layers have an empty margin, where Origin gives no Breslow-Day test.
    assert!(
        out.contains("D = p2: 12 rows, 2 x 2 table") && out.contains("no Breslow-Day test (an empty margin"),
        "{out}"
    );
    // There is no X column to limit: refused before anything runs.
    let (ok, _, err) = argos(&["analyze", "crosstab", path.to_str().unwrap(), "--y", "A,B", "--x-range", "1:3"]);
    assert!(!ok && err.contains("no X column to limit") && err.contains("--rows"), "{err}");
    let (ok, out, err) = argos(&["analyze", "crosstab", path.to_str().unwrap(), "--y", "A,B", "--rows", "1:6"]);
    assert!(ok && out.contains("Crosstab1"), "{err}");
}

#[test]
fn crosstab_measures_of_association_and_the_contingency_table_input() {
    let dir = scratch("crosstab-assoc");
    let path = dir.join("counts.csv");
    std::fs::write(&path, "p,12,5,2\nq,3,9,8\n").unwrap();
    let export = dir.join("out.csv");
    let file = path.to_str().unwrap();
    // One column of counts for each level; the numbers of crates/calc/tests/it/crosstab_association_reference.rs.
    let base = ["analyze", "crosstab", file, "--y", "A,B,C,D", "--contingency"];
    let more = ["--association", "gamma,ucoeff", "--contribution", "--export", export.to_str().unwrap()];
    let (ok, out, err) = argos(&[&base[..], &more[..]].concat());
    assert!(ok, "{err}");
    assert!(out.contains("Gamma = 0.7244") && out.contains("Uncertainty Coefficient R|C = 0.1993"), "{out}");
    assert!(!out.contains("Phi ="), "only the chosen measures: {out}");
    let exported = std::fs::read_to_string(&export).unwrap();
    for part in ["Measure of Association", "Asymptotic SE", "Contribution to Chi-Square", "0.1489465449566"] {
        assert!(exported.contains(part), "{part} in {exported}");
    }
    let (ok, out, _) = argos(&[&base[..], &["--association", "all"]].concat());
    assert!(ok && out.contains("Phi =") && out.contains("Lambda Symmetric ="), "{out}");
    // Without the measures the report is the plain one.
    let (ok, out, _) = argos(&base);
    assert!(ok && !out.contains("Measures of association"), "{out}");
    let (ok, _, err) = argos(&["analyze", "crosstab", file, "--y", "A,B", "--contingency"]);
    assert!(!ok && err.contains("at least two columns of counts"), "{err}");
}

#[test]
fn anova2_refuses_dunnett_and_an_x_range() {
    let dir = scratch("anova2-dunnett");
    let data = design_file(&dir);
    let file = data.to_str().unwrap();
    let (ok, _, err) = argos(&["analyze", "anova2", file, "--y", "dose,batch,response", "--comparison", "dunnett"]);
    assert!(!ok && err.contains("one-way ANOVA only"), "{err}");
    let (ok, _, err) = argos(&["analyze", "anova2", file, "--y", "dose,batch,response", "--x-range", "1:3"]);
    assert!(!ok && err.contains("no X column to limit"), "{err}");
}

/// T26: a column of outcomes gives the proportion test the counts of its success value, as typed counts do.
#[test]
fn raw_outcomes_run_the_proportion_test_from_the_command_line() {
    let dir = scratch("proptest-raw");
    let path = dir.join("outcomes.csv");
    // Seven "yes" (one as "Yes"), three "no", one empty cell.
    let mut text = String::from("result,group,n\nunits,,\n");
    for v in ["yes", "Yes", "no", "yes", "yes", "no", "yes", "yes", "no", "yes", ""] {
        text.push_str(&format!("{v},A,1\n"));
    }
    std::fs::write(&path, text).unwrap();
    let file = path.to_str().unwrap();
    let (ok, typed, err) = argos(&["analyze", "proptest", file, "--successes", "7", "--size", "10"]);
    assert!(ok, "{err}");
    let (ok, raw, err) = argos(&["analyze", "proptest", file, "-y", "result", "--success-value", "yes"]);
    assert!(ok, "{err}");
    // The same report as the typed counts, with the note of the counted rows in front.
    assert!(raw.contains("\"yes\" in 7 of 10 rows, 1 left out"), "{raw}");
    let rest: Vec<&str> = raw.lines().filter(|l| !l.starts_with("A: \"")).collect();
    assert_eq!(rest, typed.lines().collect::<Vec<_>>(), "raw:\n{raw}\ntyped:\n{typed}");
    assert!(raw.contains("One-sample proportion test"), "{raw}");
    let (ok, _, err) = argos(&["analyze", "proptest", file, "-y", "result", "--success-value", "yess"]);
    assert!(!ok && err.contains("\"yes\""), "{err}");
    let (ok, _, err) = argos(&["analyze", "proptest", file, "--success-value", "yes"]);
    assert!(!ok && err.contains("--y"), "{err}");
    let (ok, _, err) =
        argos(&["analyze", "proptest", file, "-y", "result", "--success-value", "yes", "--successes", "7"]);
    assert!(!ok && (err.contains("cannot be used") || err.contains("conflict")), "{err}");
}

/// T26: the help of the proportion test says that raw outcomes are counted in the --y column, and that typed counts
/// leave the data file to name the workbook only.
#[test]
fn proptest_help_says_where_the_outcomes_are_counted() {
    let (ok, out, err) = argos(&["analyze", "proptest", "--help"]);
    assert!(ok, "{err}");
    let text: String = out.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(text.contains("--success-value the outcomes are counted in the --y column"), "{out}");
    assert!(text.contains("with typed counts the data file only names the workbook"), "{out}");
}

/// Power of the proportion and variance tests (spec `statistics.md` section 12.1, T415; scipy's numbers from
/// `tools/power-rate-ref.py`).
#[test]
fn power_of_proportion_and_variance_tests_runs_from_the_command_line() {
    let run = |args: &[&str]| argos(&[&["analyze", "power"], args].concat());
    let (ok, out, err) = run(&["--test", "one-proportion", "--mean1", "0.6", "--mean2", "0.5", "--sizes", "100"]);
    assert!(ok, "{err}");
    assert!(out.contains("One-proportion test") && out.contains("0.516"), "{out}");
    let (ok, out, err) = run(&["--test", "two-variances", "--mean1", "2", "--mean2", "1", "--powers", "0.8"]);
    assert!(ok && out.contains("Two-sample variance test") && out.contains("per group"), "{err} {out}");
    let (ok, _, err) = run(&["--test", "two-proportions", "--sizes", "10"]);
    assert!(!ok && err.contains("between 0 and 1"), "{err}");
    // T500: the exact one-proportion test, the pooled two-proportion test with unequal groups, misplaced options.
    let (ok, out, err) =
        run(&["--test", "one-proportion", "--mean1", "0.7", "--mean2", "0.5", "--sizes", "20", "--exact"]);
    assert!(ok && out.contains("exact binomial test") && out.contains("0.416"), "{err} {out}");
    let (ok, out, err) = run(&[
        "--test",
        "two-proportions",
        "--mean1",
        "0.6",
        "--mean2",
        "0.4",
        "--sizes",
        "40",
        "--pooled",
        "--ratio",
        "2",
    ]);
    assert!(ok && out.contains("pooled") && out.contains("0.544") && out.contains("2 times as many"), "{err} {out}");
    let (ok, _, err) = run(&["--test", "one-variance", "--mean1", "2", "--mean2", "1", "--sizes", "20", "--exact"]);
    assert!(!ok && err.contains("for one proportion"), "{err}");
}

/// T770: the numbers printed in OriginLab's tutorial "Power and Sample Size" (docs.originlab.com).
#[test]
fn power_and_estimation_sizes_of_the_published_tutorial_run_from_the_command_line() {
    let run = |args: &str| {
        let args: Vec<&str> = args.split(' ').collect();
        let (ok, out, err) = argos(&[&["analyze"], &args[..]].concat());
        (ok, out.lines().map(|l| l.split_whitespace().collect::<Vec<_>>().join(" ")).collect::<Vec<_>>(), err)
    };
    let table = |args: &str, rows: &[&str]| {
        let (ok, out, err) = run(args);
        assert!(ok, "{args}: {err}");
        assert_eq!(out[..rows.len()], *rows, "{args}");
        out
    };
    let sizes = "Target Power Sample Size Actual Power";
    // The pooled test is the default; --pooled may still be written, --unpooled is Argos's other formula.
    let two = "power --test two-proportions --mean1 0.3 --mean2 0.15 --side greater --powers 0.8";
    let out = table(two, &[sizes, "0.8 95 0.800824"]);
    assert_eq!(run(&format!("{two} --pooled")).1, out);
    table(&format!("{two} --unpooled"), &[sizes, "0.8 93 0.80098"]);
    table(
        "power --test one-poisson-rate --mean1 8 --mean2 5 --side greater --powers 0.8,0.9,0.95",
        &[sizes, "0.8 5 0.857991", "0.9 6 0.902806", "0.95 8 0.9554"],
    );
    table(
        "power --test two-poisson-rates --mean1 12 --mean2 8 --side greater --powers 0.8",
        &[sizes, "0.8 8 0.811913"],
    );
    let vars = "power --test two-variances --mean1 0.75 --mean2 1 --sizes 40,50";
    table(vars, &["Sample Size Levene's Power F Test Power", "40 0.128775 0.142264", "50 0.151643 0.167826"]);
    table(&format!("{vars} --variance-method f"), &["Sample Size Power", "40 0.142264"]);
    // Several alternatives, and a saved project with the curves.
    let dir = scratch("power-curve");
    let file = dir.join("power.argos");
    let out = table(
        &format!(
            "power --test one-proportion --mean2 0.02 --alternatives 0.05,0.06 --side greater --powers 0.8 --curve \
             --save {}",
            file.display()
        ),
        &["Alternative Proportion Target Power Sample Size Actual Power", "0.05 0.8 191 0.801156"],
    );
    assert!(out[2].starts_with("0.06 0.8 "), "{out:?}");
    let saved = argos_io::project_file::load(&file).unwrap();
    assert_eq!((saved.workbooks().count(), saved.graphs().count()), (1, 1));
    // Exposures: four units of one hour are one of four hours.
    let one = run("power --test two-poisson-rates --mean1 3 --mean2 2 --sizes 20").1;
    let long = run("power --test two-poisson-rates --mean1 3 --mean2 2 --sizes 5 --exposure 4").1;
    assert_eq!(one[1].rsplit(' ').next(), long[1].rsplit(' ').next());
    // Sample size for estimation.
    let mean = "estimation-size --value 200 --margins 25";
    table(mean, &["Margin of Error Sample Size Actual Margin", "25 249 24.9634"]);
    table(&format!("{mean} --sd-known"), &["Margin of Error Sample Size Actual Margin", "25 246 24.9925"]);
    table(
        "estimation-size --parameter proportion --value 0.5 --sizes 100",
        &["Sample Size Margin of Error Lower Margin Upper Margin"],
    );
    for (args, why) in [
        ("power --test two-proportions --mean1 0.3 --mean2 0.15 --side less --powers 0.8", "other direction"),
        ("power --test one-variance --mean1 2 --sizes 20 --unpooled", "--unpooled is for the two-proportion"),
        ("power --test one-poisson-rate --mean1 8 --mean2 5 --sizes 10 --pooled", "--pooled is for the two-proportion"),
        ("power --test one-sample --sizes 10 --pooled", "--pooled is for the two-proportion"),
        ("power --test one-variance --mean1 2 --sizes 20 --exposure 2", "Poisson rate"),
        ("power --test one-poisson-rate --mean1 2 --sizes 20 --exposure 0", "above 0"),
        ("power --test two-poisson-rates --mean1 2 --sizes 20 --exposure 1,2,3", "one value, or two"),
        ("estimation-size --value 2", "either --margins"),
        ("estimation-size --value 2 --margins 1 --exposure 3", "Poisson rate"),
        ("estimation-size --parameter sd --value 2 --margins 1 --sd-known", "for the mean"),
        ("estimation-size --parameter proportion --value 1.5 --margins 0.1", "between 0 and 1"),
        ("estimation-size --value 2 --margins 1 --level 100", "between 0 and 100"),
    ] {
        let (ok, _, err) = run(args);
        assert!(!ok && err.contains(why), "{args}: {err}");
    }
}

#[test]
fn power_needs_no_file_and_prints_origins_numbers() {
    // Two samples, means 5 and 6, sd 1.5, n = 10 per group: Origin gives 0.2921101.
    let (ok, out, err) = argos(&[
        "analyze",
        "power",
        "--test",
        "two-sample",
        "--mean1",
        "5",
        "--mean2",
        "6",
        "--sd",
        "1.5",
        "--sizes",
        "10,30",
    ]);
    assert!(ok, "{err}");
    assert!(out.contains("0.29211") && out.contains("0.71873"), "{out}");
    let (ok, out, err) = argos(&[
        "analyze",
        "power",
        "--test",
        "two-sample",
        "--mean1",
        "5",
        "--mean2",
        "6",
        "--sd",
        "1.5",
        "--powers",
        "0.8,0.9",
    ]);
    assert!(ok, "{err}");
    assert!(out.contains("37") && out.contains("49"), "{out}");
    let (ok, _, err) = argos(&["analyze", "power", "--test", "anova"]);
    assert!(!ok && err.contains("either --sizes"), "{err}");
}

#[test]
fn bin2d_counts_points_in_a_grid() {
    let dir = scratch("bin2d");
    let file = dir.join("points.csv");
    let x = [0.5, 1.5, 2.5, 3.5, 4.5, 5.5, 6.5, 7.5, 8.5, 9.5, 1.2, 1.7, 2.2, 8.1, 8.8, 10.0, 0.0];
    let y = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0, 2.2, 2.7, 9.1, 0.4, 3.3, 5.0, 0.0];
    let text: String =
        std::iter::once("x,y\n".to_string()).chain(x.iter().zip(y).map(|(a, b)| format!("{a},{b}\n"))).collect();
    std::fs::write(&file, text).unwrap();
    let file = file.to_str().unwrap();
    let grid = ["--x-min", "0", "--x-max", "10", "--x-inc", "2", "--y-min", "0", "--y-max", "10", "--y-inc", "5"];
    let args: Vec<&str> = ["analyze", "bin2d", file, "--y", "y"].into_iter().chain(grid).collect();
    let (ok, out, err) = argos(&args);
    assert!(ok, "{err}");
    assert!(out.contains("Binning2D1") && out.contains("17 points") && out.contains("5 X bins by 2 Y bins"), "{out}");
    let args: Vec<&str> = ["analyze", "bin2d", file, "--y", "x,y", "--stat", "mean"].into_iter().chain(grid).collect();
    let (ok, out, err) = argos(&args);
    assert!(ok, "{err}");
    assert!(out.contains("(mean)"), "{out}");
    let (ok, _, err) = argos(&["analyze", "bin2d", file, "--y", "y", "--stat", "mode"]);
    assert!(!ok && err.contains("mode"), "{err}");
}

#[test]
fn discfreq_counts_the_distinct_values() {
    let dir = scratch("discfreq");
    let file = dir.join("cats.csv");
    std::fs::write(&file, "kind,n\nb,3\na,1\nB,3\nc,2\na,3\n").unwrap();
    let file = file.to_str().unwrap();
    let (ok, out, err) = argos(&["analyze", "discfreq", file, "--y", "kind,n", "--relative", "--percent"]);
    assert!(ok, "{err}");
    assert!(out.contains("DiscretFreq1") && out.contains("5 cells, 3 distinct values"), "{out}");
    let (ok, _, err) = argos(&["analyze", "discfreq", file, "--y", "kind", "--no-count"]);
    assert!(!ok && err.contains("at least one"), "{err}");
}

/// Discriminant analysis (spec `statistics.md` section 56) on Fisher's iris data; the numbers printed by OriginLab's
/// tutorial are checked in `crates/calc/tests/it/discriminant_reference.rs`.
#[test]
fn discriminant_analysis_runs_from_the_command_line() {
    let dir = scratch("discriminant");
    let path = dir.join("iris.csv");
    std::fs::write(&path, include_str!("../../../calc/tests/data/iris_fisher.csv")).unwrap();
    let file = path.to_str().unwrap();
    let project = dir.join("discrim.argos");
    let y = "A,B,C,D,E";
    let (ok, out, err) = argos(&[
        "analyze",
        "discriminant",
        file,
        "--y",
        y,
        "--all",
        "--cross-validation",
        "--test",
        "A,B,C,D",
        "--test-rows",
        "121:150",
        "--summary-plot",
        "--save",
        project.to_str().unwrap(),
    ]);
    assert!(ok, "{err}");
    for text in ["2.00% (3 of 150 rows", "Cross-validation of training data is 2.00%", "significantly 2", "30 test"] {
        assert!(out.contains(text), "{text}: {out}");
    }
    let (ok, info, err) = argos(&["info", project.to_str().unwrap()]);
    assert!(ok, "{err}");
    for name in [
        "Discrim1",
        "Training Result1",
        "Test Result1",
        "Canonical Scores1",
        "Canonical Score Plot",
        "Classification Summary Plot",
    ] {
        assert!(info.contains(name), "{name}: {info}");
    }
    let (ok, out, err) =
        argos(&["analyze", "discriminant", file, "--y", y, "--quadratic", "--priors", "proportional", "--no-graph"]);
    assert!(ok, "{err}");
    assert!(out.contains("Quadratic discriminant function, proportional prior"), "{out}");
    let (ok, _, err) = argos(&["analyze", "discriminant", file, "--y", y, "--priors", "even"]);
    assert!(!ok && err.contains("equal or proportional"), "{err}");
    let (ok, _, err) = argos(&["analyze", "discriminant", file, "--y", "A,A,E"]);
    assert!(!ok && err.contains("singular"), "{err}");
    let (ok, _, err) = argos(&["analyze", "discriminant", file, "--y", y, "--test", "A,B"]);
    assert!(!ok && err.contains("one column for each"), "{err}");
    // No default columns: the numeric Y columns would leave the text group out.
    let (ok, out, err) = argos(&["analyze", "discriminant", file]);
    assert!(!ok && err.contains("then the group column with --y"), "{out}{err}");
    let (ok, _, err) = argos(&["analyze", "discriminant", file, "--y", "E,A,B,C,D"]);
    assert!(!ok && err.contains("the group column has to be the last one chosen"), "{err}");
}

/// Groups are told apart by their exact values, the notes name worksheet rows and groups, and every table that the
/// window can turn off has a switch.
#[test]
fn discriminant_groups_notes_and_table_switches() {
    let dir = scratch("discriminant_groups");
    let write = |name: &str, text: &str| {
        let path = dir.join(name);
        std::fs::write(&path, text).unwrap();
        path.to_str().unwrap().to_string()
    };
    let mut text = "A,B,group\n".to_string();
    for (g, group) in ["20240112", "20240305"].iter().enumerate() {
        for i in 0..6 {
            text += &format!("{},{},{group}\n", g * 5 + i, g * 3 + (i * i) % 7);
        }
    }
    let dates = write("dates.csv", &text);
    let (ok, out, err) = argos(&["analyze", "discriminant", &dates, "--y", "A,B,C"]);
    assert!(ok, "{err}");
    assert!(out.contains("in 2 groups") && out.contains("20240112") && out.contains("20240305"), "{out}");
    let decimals = write("dose.csv", &text.replace("20240112", "298.15").replace("20240305", "298.18"));
    let (ok, out, err) = argos(&["analyze", "discriminant", &decimals, "--y", "A,B,C"]);
    assert!(ok, "{err}");
    assert!(out.contains("298.15") && out.contains("298.18"), "{out}");

    // Worksheet rows 1 and 7 are incomplete. Without row 8 the two rows left in group b have no covariance matrix.
    let gaps = write("gaps.csv", "x,y,g\n,1,a\n1,2,a\n2,4,a\n3,3,a\n4,7,a\n5,5,a\n,2,b\n8,1,b\n9,6,b\n10,8,b\n");
    let y = "A,B,C";
    let (ok, out, err) = argos(&["analyze", "discriminant", &gaps, "--y", y, "--cross-validation", "--quadratic"]);
    assert!(ok, "{err}");
    assert!(out.contains("without row 8 the covariance matrix of group b is singular"), "{out}");
    let one = write("one.csv", "x,y,g\n1,2,a\n2,4,a\n3,3,a\n4,7,a\n8,1,b\n9,6,b\n10,8,b\n4,4,c\n");
    let (ok, out, err) = argos(&["analyze", "discriminant", &one, "--y", y, "--cross-validation", "--equality"]);
    assert!(ok, "{err}");
    assert!(out.contains("group c has one row, which cannot be left out"), "{out}");
    assert!(out.contains("the covariance matrix of group c is singular"), "{out}");

    let comments = |switches: &[&str]| {
        let out = dir.join("out.argos");
        let mut args = vec!["analyze", "discriminant", &dates, "--y", y, "--cross-validation", "--test", "A,B"];
        args.extend(switches);
        args.extend(["--save", out.to_str().unwrap()]);
        let (ok, _, err) = argos(&args);
        assert!(ok, "{err}");
        // The titles of the report's tables are the comments of its columns.
        let p = argos_io::project_file::load(&out).unwrap();
        let book = p.workbooks().next().unwrap();
        let report = book.sheets.iter().find(|s| s.name == "Discrim1").unwrap();
        report.columns.iter().map(|c| c.comments.as_str()).collect::<Vec<_>>().join("\n")
    };
    let all = comments(&[]);
    let off = comments(&["--no-statistics", "--no-scores", "--no-summary"]);
    for table in ["Descriptive Statistics", "Canonical Group Means", "Classification Summary", "Error Rate"] {
        assert!(all.contains(table), "{table}: {all}");
        assert!(!off.contains(table), "{table}: {off}");
    }
    assert!(!off.contains("Cross-validation Summary"), "{off}");
    let out = dir.join("no_posterior.argos");
    let args = ["analyze", "discriminant", &dates, "--y", y, "--no-posterior", "--save", out.to_str().unwrap()];
    let (ok, _, err) = argos(&args);
    assert!(ok, "{err}");
    let p = argos_io::project_file::load(&out).unwrap();
    let training = p.workbooks().next().unwrap().sheets.iter().find(|s| s.name == "Training Result1").unwrap();
    assert!(training.columns.iter().all(|c| !c.comments.contains("Post Probabilities")));
}

/// Principal component analysis (spec `statistics.md` section 17). The numbers are checked against Origin in
/// `crates/calc/tests/it/origin_pca.rs`; here the wiring.
#[test]
fn principal_component_analysis_runs_from_the_command_line() {
    let dir = scratch("pca");
    let path = dir.join("table.csv");
    std::fs::write(&path, "a,b,c\n1,2.3,3\n2,3.9,1\n3,6.4,4\n4,7.8,1\n5,10.4,5\n6,11.9,9\n7,14.2,2\n8,15.8,6\n")
        .unwrap();
    let file = path.to_str().unwrap();
    let project = dir.join("pca.argos");
    let (ok, out, err) = argos(&["analyze", "pca", file, "--y", "a,b,c", "--save", project.to_str().unwrap()]);
    assert!(ok, "{err}");
    for name in ["Eigenvalue", "Percent of variance", "PC1", "PC3", "PCA1", "Loadings of PC1"] {
        assert!(out.contains(name), "{name}: {out}");
    }
    assert!(!out.contains("Chi-square"), "{out}");
    let (ok, info, err) = argos(&["info", project.to_str().unwrap()]);
    assert!(ok, "{err}");
    assert!(info.contains("Principal Component 1") && info.contains("Coefficients of PC2"), "{info}");
    // Origin's pca draws a scree plot, a loading plot and a biplot; a score plot is a switch.
    for graph in ["Scree Plot", "Loading Plot", "Biplot"] {
        assert!(info.contains(graph), "{graph}: {info}");
    }
    assert!(!info.contains("Scores Plot"), "{info}");
    let more = dir.join("pca-more.argos");
    let (ok, _, err) = argos(&[
        "analyze",
        "pca",
        file,
        "--y",
        "a,b,c",
        "--components",
        "3",
        "--score-plot",
        "--x-component",
        "2",
        "--y-component",
        "3",
        "--no-biplot",
        "--save",
        more.to_str().unwrap(),
    ]);
    assert!(ok, "{err}");
    let (ok, info, err) = argos(&["info", more.to_str().unwrap()]);
    assert!(ok, "{err}");
    assert!(info.contains("Scores Plot") && info.contains("Loading Plot") && !info.contains("Biplot"), "{info}");
    let (ok, out, err) =
        argos(&["analyze", "pca", file, "--y", "a,b,c", "--covariance", "--components", "3", "--no-graph"]);
    assert!(ok, "{err}");
    assert!(out.contains("Chi-square") && out.contains("covariance"), "{out}");
    let (ok, _, err) = argos(&["analyze", "pca", file, "--y", "a"]);
    assert!(!ok && err.contains("at least two columns"), "{err}");
}

/// Quantile regression (spec `statistics.md` section 29, T342): independent columns, then the dependent one.
#[test]
fn quantile_regression_runs_from_the_command_line() {
    let dir = scratch("quantreg");
    let path = dir.join("qr.csv");
    let mut text = String::from("x,y\n");
    for i in 1..=30 {
        let x = f64::from(i);
        text.push_str(&format!("{x},{}\n", 2.0 + 0.5 * x + (7.3 * x).sin()));
    }
    std::fs::write(&path, text).unwrap();
    let file = path.to_str().unwrap();
    let (ok, out, err) = argos(&["analyze", "quantreg", file, "--y", "x,y", "--quantiles", "0.25,0.5"]);
    assert!(ok, "{err}");
    assert!(out.contains("Pseudo R-square") && out.contains("Quantile 0.25") && out.contains("QuantReg1"), "{out}");
    assert!(out.contains("x SE") && out.contains("Standard errors are robust"), "T494: {out}");
    let (ok, out, err) = argos(&["analyze", "quantreg", file, "--y", "x,y", "--se", "iid", "--no-graph"]);
    assert!(ok && out.contains("identically distributed"), "{err} {out}");
    let (ok, out, err) = argos(&["analyze", "quantreg", file, "--y", "x,y", "--se", "none", "--no-graph"]);
    assert!(ok && !out.contains("x SE"), "{err} {out}");
    let (ok, out, err) = argos(&["analyze", "quantreg", file, "--y", "x,y", "--no-intercept", "--no-graph"]);
    assert!(ok && !out.contains("Intercept"), "{err} {out}");
    let (ok, _, err) = argos(&["analyze", "quantreg", file, "--y", "x,y", "--quantiles", "1.2"]);
    assert!(!ok && err.contains("between 0 and 1"), "{err}");
}

/// Pivot table with Combine, extra values and the parameter row (spec `workbook-model.md` 13n, T811).
#[test]
fn pivot_table_combines_small_values_from_the_command_line() {
    let dir = scratch("pivot");
    let path = dir.join("p.csv");
    std::fs::write(
        &path,
        "year,cat,cost\n2001,Bikes,500\n2002,Bikes,600\n2003,Bikes,700\n2003,Hats,20\n2003,Socks,10\n",
    )
    .unwrap();
    let file = path.to_str().unwrap();
    let out_file = dir.join("out.tsv");
    let out_path = out_file.to_str().unwrap();
    let base = ["analyze", "pivot", file, "--row", "year", "--column", "cat", "--data", "cost", "--method", "sum"];
    let run = |more: &[&str]| argos(&[&base[..], more].concat());
    let (ok, out, err) = run(&[
        "--sort-rows",
        "label",
        "--combine",
        "column",
        "--threshold",
        "30",
        "--label",
        "Small",
        "--extra-rows",
        "2004",
        "--export",
        out_path,
    ]);
    assert!(ok && out.contains("sheet Pivot1: 4 rows, 3 columns"), "{err} {out}");
    let table = std::fs::read_to_string(&out_file).unwrap();
    assert!(table.contains("Bikes") && table.contains("Small") && table.contains("2004\t0\t0"), "{table}");
    assert!(!table.contains("Hats"), "{table}");
    let (ok, out, err) = run(&["--combine", "column", "--mode", "top", "--threshold", "2", "--export", out_path]);
    assert!(ok && out.contains("4 columns"), "{err} {out}");
    assert!(std::fs::read_to_string(&out_file).unwrap().contains("Others"));
    let (ok, _, err) = run(&["--combine", "column"]);
    assert!(!ok && err.contains("percent"), "{err}");
    let (ok, _, err) = run(&["--combine", "column", "--mode", "ref-top", "--threshold", "1", "--reference", "1999"]);
    assert!(!ok && err.contains("no row"), "{err}");
    let (ok, _, err) = run(&["--rows", "1:3"]);
    assert!(!ok && err.contains("whole sheet"), "{err}");
    let (ok, _, err) = argos(&["analyze", "pivot", file, "--row", "year", "--column", "cat", "--method", "max"]);
    assert!(!ok && err.contains("--data"), "{err}");
}

/// Category labels that are negative numbers, and options that the chosen settings do not use (T811).
#[test]
fn pivot_table_takes_negative_labels_and_refuses_options_it_would_ignore() {
    let dir = scratch("pivot_neg");
    let path = dir.join("p.csv");
    std::fs::write(&path, "k,cat,v\n-1,-7,5\n-1,2,1\n2,2,3\n").unwrap();
    let file = path.to_str().unwrap();
    let base = ["analyze", "pivot", file, "--row", "k", "--column", "cat", "--data", "v", "--method", "sum"];
    let run = |more: &[&str]| argos(&[&base[..], more].concat());
    let (ok, out, err) = run(&[
        "--combine",
        "column",
        "--mode",
        "ref-top",
        "--threshold",
        "1",
        "--reference",
        "-1",
        "--extra-rows",
        "-3|4",
        "--extra-columns",
        "-8|9",
    ]);
    assert!(ok && out.contains("sheet Pivot1: 4 rows"), "{err} {out}");
    let (ok, _, err) = run(&["--combine", "column", "--threshold", "-5"]);
    assert!(!ok && err.contains("must not be negative"), "{err}");
    for unused in
        [["--mode", "top"], ["--mode", "percent"], ["--threshold", "3"], ["--reference", "2"], ["--label", "x"]]
    {
        let (ok, _, err) = run(&unused);
        assert!(!ok && err.contains("--combine"), "{unused:?}: {err}");
    }
    let (ok, _, err) = run(&["--combine", "column", "--threshold", "3", "--reference", "2"]);
    assert!(!ok && err.contains("ref-percent"), "{err}");
    let (ok, _, err) = run(&["--param-from", "L"]);
    assert!(!ok && err.contains("--info param"), "{err}");
}

/// Time series pivot (spec `statistics.md` section 32, T358).
#[test]
fn time_series_pivot_runs_from_the_command_line() {
    let dir = scratch("timepivot");
    let path = dir.join("tp.csv");
    std::fs::write(&path, "t,v\n2026-01-05 09:00,1\n2026-01-05 17:00,3\n2026-01-06 08:00,10\n2026-02-01 12:00,7\n")
        .unwrap();
    let file = path.to_str().unwrap();
    let (ok, out, err) = argos(&["analyze", "timepivot", file, "--y", "v", "--period", "month", "--stat", "sum"]);
    assert!(ok, "{err}");
    assert!(out.contains("2026-01") && out.contains("2026-02") && out.contains("Sum of"), "{out}");
    assert!(out.contains("2 period(s)") && out.contains("TimePivot1"), "{out}");
    let (ok, out, err) = argos(&["analyze", "timepivot", file, "--y", "v"]);
    assert!(ok && out.contains("3 period(s)"), "{err} {out}");
    let (ok, _, err) = argos(&["analyze", "timepivot", file, "--y", "v", "--period", "fortnight"]);
    assert!(!ok && err.contains("--period"), "{err}");
    // Custom intervals and fiscal years (T404): 12 hours; fiscal quarters from October.
    let (ok, out, err) = argos(&["analyze", "timepivot", file, "--y", "v", "--period", "hour", "--every", "12"]);
    assert!(ok && out.contains("4 period(s)") && out.contains("12 hours"), "{err} {out}");
    let (ok, out, err) =
        argos(&["analyze", "timepivot", file, "--y", "v", "--period", "quarter", "--fiscal-start", "10"]);
    assert!(ok && out.contains("FY2026 Q2") && out.contains("1 period(s)"), "{err} {out}");
    let (ok, _, err) = argos(&["analyze", "timepivot", file, "--y", "v", "--fiscal-start", "13"]);
    assert!(!ok && err.contains("--fiscal-start"), "{err}");
    // A second grouping (T420): per month, by weekday (Mon 5 Jan, Tue 6 Jan, Sun 1 Feb).
    let (ok, out, err) = argos(&["analyze", "timepivot", file, "--y", "v", "--period", "month", "--by", "weekday"]);
    assert!(
        ok && out.contains("Mean of v (Mon)") && out.contains("(Sun)") && out.contains("3 group(s)"),
        "{err} {out}"
    );
    // By the day of the month (T420): 5 and 6 January, 1 February; by the minute of the hour: all at :00.
    let (ok, out, err) = argos(&["analyze", "timepivot", file, "--y", "v", "--period", "month", "--by", "monthday"]);
    assert!(ok && out.contains("Mean of v (5)") && out.contains("(6)") && out.contains("(1)"), "{err} {out}");
    let (ok, out, err) = argos(&["analyze", "timepivot", file, "--y", "v", "--by", "minute"]);
    assert!(ok && out.contains("Mean of v (:00)") && out.contains("1 group(s)"), "{err} {out}");
    let (ok, _, err) = argos(&["analyze", "timepivot", file, "--y", "v", "--by", "fortnight"]);
    assert!(!ok && err.contains("--by") && err.contains("monthday"), "{err}");
}

/// Manhattan plot (spec `statistics.md` section 33, T362).
#[test]
fn manhattan_plot_runs_from_the_command_line() {
    let dir = scratch("manhattan");
    let path = dir.join("gwas.csv");
    std::fs::write(&path, "chrom,pos,p\n1,10,0.5\n1,100,1e-9\n2,20,0.01\n2,50,2e-8\nX,5,0.3\n").unwrap();
    let file = path.to_str().unwrap();
    let (ok, out, err) = argos(&["analyze", "manhattan", file, "--y", "chrom,pos,p"]);
    assert!(ok, "{err}");
    assert!(out.contains("3 groups, 5 points; 2 at or above the line") && out.contains("Manhattan1"), "{out}");
    let (ok, out, err) =
        argos(&["analyze", "manhattan", file, "--y", "chrom,pos,p", "--threshold", "0.05", "--no-graph"]);
    assert!(ok && out.contains("3 at or above"), "{err} {out}");
    // T505: a gap between groups and labels of the hits; a gap beyond 100 % is refused.
    let (ok, out, err) = argos(&[
        "analyze",
        "manhattan",
        file,
        "--y",
        "chrom,pos,p",
        "--threshold",
        "0.05",
        "--gap",
        "5",
        "--label-hits",
    ]);
    assert!(ok && out.contains("Manhattan"), "{err} {out}");
    let (ok, _, err) = argos(&["analyze", "manhattan", file, "--y", "chrom,pos,p", "--gap", "150"]);
    assert!(!ok && err.contains("0 to 100 percent"), "{err}");
    // Two columns are the position and the p-value with the group from the sheet's X: chrom is X itself here.
    let (ok, _, err) = argos(&["analyze", "manhattan", file, "--y", "chrom,pos"]);
    assert!(!ok && err.contains("choose the group column"), "{err}");
    let (ok, out, err) = argos(&["analyze", "manhattan", file, "--y", "pos,p"]);
    assert!(ok && out.contains("3 groups"), "the group from the X column: {err} {out}");
}

/// qPCR relative quantification and standard curve (spec `statistics.md` section 50, T397).
#[test]
fn qpcr_runs_from_the_command_line() {
    let dir = scratch("qpcr");
    let path = dir.join("q.csv");
    std::fs::write(&path, "well,sample,gene,actin\n1,ctrl,25.0,18.0\n2,ctrl,25.2,18.1\n3,ctrl,24.8,17.9\n4,treated,23.0,18.0\n5,treated,23.1,18.0\n6,treated,22.9,18.0\n").unwrap();
    let file = path.to_str().unwrap();
    let (ok, out, err) = argos(&["analyze", "qpcr", file, "--y", "sample,gene,actin"]);
    assert!(ok, "{err}");
    assert!(
        out.contains("2 groups against the control ctrl: Livak ratio")
            && out.contains("treated: ratio 4 (")
            && out.contains("qPCR1"),
        "{out}"
    );
    let (ok, out, err) =
        argos(&["analyze", "qpcr", file, "--y", "sample,gene,actin", "--e-target", "1.9", "--no-graph"]);
    assert!(ok && out.contains("Pfaffl ratio with amplification factors 1.9"), "{err} {out}");
    // T585: two reference genes (T616: then with one amplification factor each).
    let two = dir.join("two.csv");
    std::fs::write(&two, "well,sample,gene,actin,gapdh\n1,ctrl,25.0,18.0,20.0\n2,ctrl,25.2,18.1,19.9\n3,ctrl,24.8,17.9,20.1\n4,treated,23.0,18.0,21.0\n5,treated,23.1,18.0,21.0\n6,treated,22.9,18.0,21.0\n").unwrap();
    let (ok, out, err) = argos(&["analyze", "qpcr", two.to_str().unwrap(), "--y", "sample,gene,actin,gapdh"]);
    assert!(
        ok && out.contains("geometric mean of 2 genes (actin, gapdh)") && out.contains("treated: ratio 5.657 ("),
        "{err} {out}"
    );
    let (ok, out, err) = argos(&[
        "analyze",
        "qpcr",
        two.to_str().unwrap(),
        "--y",
        "sample,gene,actin,gapdh",
        "--e-references",
        "1.9,2.1",
    ]);
    // 2^2 over the geometric mean of 1.9^0 and 2.1^-1: 4 sqrt(2.1) = 5.797.
    assert!(
        ok && out.contains("amplification factors 1.9, 2.1") && out.contains("treated: ratio 5.797 ("),
        "{err} {out}"
    );
    let curve = dir.join("curve.csv");
    let mut text = String::from("well,copies,ct\n");
    for (i, q) in [10.0f64, 100.0, 1000.0, 10000.0].iter().enumerate() {
        text.push_str(&format!("{i},{q},{}\n", 30.0 - q.log10() / 2f64.log10()));
    }
    std::fs::write(&curve, text).unwrap();
    let (ok, out, err) = argos(&["analyze", "qpcr-curve", curve.to_str().unwrap(), "--y", "copies,ct"]);
    assert!(ok && out.contains("amplification factor 2 (efficiency 100 %)"), "{err} {out}");
}

/// Western blot quantification (spec `statistics.md` section 54, T584).
#[test]
fn western_blot_runs_from_the_command_line() {
    let dir = scratch("western");
    let path = dir.join("w.csv");
    std::fs::write(&path, "lane,group,target,actin\n1,ctrl,110,210\n2,ctrl,120,210\n3,ctrl,130,210\n4,drug,210,210\n5,drug,230,210\n6,drug,250,210\n").unwrap();
    let file = path.to_str().unwrap();
    let (ok, out, err) = argos(&["analyze", "western", file, "--y", "group,target,actin", "--background", "10"]);
    assert!(ok, "{err}");
    assert!(
        out.contains("6 lanes in 2 groups against the control ctrl")
            && out.contains("drug: fold change 2 (")
            && out.contains("One-way ANOVA of the fold changes: F(1, 4)"),
        "{out}"
    );
    // T621: on log2 fold changes the geometric means are 1 and 2.
    let (ok, out, err) =
        argos(&["analyze", "western", file, "--y", "group,target,actin", "--background", "10", "--log2"]);
    assert!(ok && out.contains("log2 fold changes") && out.contains("Tukey: ctrl / drug = 0.5 ("), "{err} {out}");
    let (ok, out, err) = argos(&["analyze", "western", file, "--y", "group,target,actin", "--control", "nope"]);
    assert!(!ok && (err.contains("control") || out.contains("control")), "{err} {out}");
}

/// Frequency columns of the life-data tools (spec `statistics.md` sections 37, 47 and 48, T394).
#[test]
fn life_data_frequency_columns_count_rows() {
    let dir = scratch("life_frequency");
    let short = dir.join("short.csv");
    std::fs::write(&short, "id,hours,cens,count\n1,2,0,2\n2,4,0,1\n3,6,1,3\n4,8,0,1\n5,9,1,2\n").unwrap();
    let long = dir.join("long.csv");
    std::fs::write(&long, "id,hours,cens\n1,2,0\n2,2,0\n3,4,0\n4,6,1\n5,6,1\n6,6,1\n7,8,0\n8,9,1\n9,9,1\n").unwrap();
    let (s, l) = (short.to_str().unwrap(), long.to_str().unwrap());
    let (ok, a, err) = argos(&["analyze", "lifedist", s, "--y", "hours,cens,count", "--frequency", "--no-graph"]);
    assert!(ok, "{err}");
    let (ok, b, err) = argos(&["analyze", "lifedist", l, "--y", "hours,cens", "--no-graph"]);
    assert!(ok, "{err}");
    let fit = |out: &str| {
        out.lines()
            .find(|l| l.contains("fit to"))
            .map(|l| l.split(':').skip(1).collect::<Vec<_>>().join(":"))
            .unwrap_or_default()
    };
    assert_eq!(fit(&a), fit(&b), "{a}\n{b}");
    assert!(a.contains("fit to 9 cases"), "{a}");
    let bad = dir.join("bad.csv");
    std::fs::write(&bad, "id,hours,cens,count\n1,2,0,2\n2,4,0,0.5\n3,6,1,3\n").unwrap();
    let (ok, _, err) = argos(&["analyze", "lifedist", bad.to_str().unwrap(), "--y", "hours,cens,count", "--frequency"]);
    assert!(!ok && err.contains("frequency must be a whole number"), "{err}");
}

/// Cox proportional hazards (spec `statistics.md` section 52, T408).
#[test]
fn cox_regression_runs_from_the_command_line() {
    let dir = scratch("cox");
    let path = dir.join("cox.csv");
    let mut text = String::from("id,group,months,cens\n");
    for i in 0..30 {
        let g = i % 2;
        let t = (5.0 + f64::from(i * 7 % 11)) / (1.0 + f64::from(g));
        text.push_str(&format!("{i},{g},{t},{}\n", i32::from(i % 9 == 4)));
    }
    std::fs::write(&path, text).unwrap();
    let file = path.to_str().unwrap();
    let (ok, out, err) = argos(&["analyze", "cox", file, "--y", "group,months,cens"]);
    assert!(ok, "{err}");
    assert!(
        out.contains("Cox proportional hazards (Breslow ties)") && out.contains("30 cases") && out.contains("Cox1"),
        "{out}"
    );
    let (ok, out, err) =
        argos(&["analyze", "cox", file, "--y", "group,months,cens", "--confidence", "90", "--no-graph"]);
    assert!(ok && out.contains("HR lower 90%"), "{err} {out}");
    // Efron ties (T445).
    let (ok, out, err) = argos(&["analyze", "cox", file, "--y", "group,months,cens", "--ties", "efron", "--no-graph"]);
    assert!(ok && out.contains("Cox proportional hazards (Efron ties)"), "{err} {out}");
    let (ok, _, err) = argos(&["analyze", "cox", file, "--y", "group,months,cens", "--ties", "exact"]);
    assert!(!ok && err.contains("--ties"), "{err}");
    // Strata (T451): three sites.
    let sites = dir.join("sites.csv");
    let mut text = String::from(
        "group,months,cens,site
",
    );
    for i in 0..30 {
        let g = i % 2;
        let t = (5.0 + f64::from(i * 7 % 11)) / (1.0 + f64::from(g));
        text.push_str(&format!(
            "{g},{t},{},{}
",
            i32::from(i % 9 == 4),
            ["north", "south", "east"][(i / 10) as usize]
        ));
    }
    std::fs::write(&sites, text).unwrap();
    let sites = sites.to_str().unwrap();
    let (ok, out, err) = argos(&["analyze", "cox", sites, "--y", "group,months,cens,site", "--strata", "--no-graph"]);
    assert!(ok && out.contains("3 strata: east, north, south"), "{err} {out}");
    // Residuals and a curve at given values (T457).
    let (ok, out, err) =
        argos(&["analyze", "cox", file, "--y", "group,months,cens", "--at", "1", "--residuals", "--no-graph"]);
    assert!(ok && out.contains("survival at B: group = 1") && out.contains("Residuals: martingale"), "{err} {out}");
    let (ok, out, err) = argos(&["analyze", "cox", file, "--y", "group,months,cens", "--ph-test", "--no-graph"]);
    assert!(ok && out.contains("Grambsch-Therneau") && out.contains("global chi-square"), "{err} {out}");
    // T503: the Kaplan-Meier time scale.
    let (ok, out, err) =
        argos(&["analyze", "cox", file, "--y", "group,months,cens", "--ph-test", "--ph-transform", "km", "--no-graph"]);
    assert!(ok && out.contains("against 1 - the Kaplan-Meier estimate"), "{err} {out}");
    // T503: the scaled Schoenfeld residual graphs, independent of --no-graph; only with --ph-test.
    let (ok, out, err) =
        argos(&["analyze", "cox", file, "--y", "group,months,cens", "--ph-test", "--ph-graph", "--no-graph"]);
    assert!(ok && out.contains("The residual graphs draw b + d V r"), "{err} {out}");
    let (ok, _, err) = argos(&["analyze", "cox", file, "--y", "group,months,cens", "--ph-graph"]);
    assert!(!ok && err.contains("--ph-test"), "{err}");
    let (ok, _, err) = argos(&["analyze", "cox", file, "--y", "group,months,cens", "--at", "1,2"]);
    assert!(!ok && err.contains("one value per covariate"), "{err}");
    let (ok, _, err) = argos(&["analyze", "cox", file, "--y", "months,cens"]);
    assert!(!ok && err.contains("covariate"), "{err}");
}

/// Life data regression (spec `statistics.md` section 48, T391).
#[test]
fn life_data_regression_runs_from_the_command_line() {
    let dir = scratch("lifereg");
    let path = dir.join("lr.csv");
    let mut text = String::from("id,dose,hours,cens\n");
    for i in 0..20 {
        let dose = f64::from(i % 2);
        let hours = (2.0 - 0.8 * dose + 0.3 * (f64::from(i) * 1.3).sin()).exp();
        text.push_str(&format!("{i},{dose},{hours},{}\n", i32::from(i % 7 == 3)));
    }
    std::fs::write(&path, text).unwrap();
    let file = path.to_str().unwrap();
    let (ok, out, err) = argos(&["analyze", "lifereg", file, "--y", "dose,hours,cens"]);
    assert!(ok, "{err}");
    // Residuals (T532).
    let (ok, res, err) = argos(&["analyze", "lifereg", file, "--y", "dose,hours,cens", "--residuals"]);
    assert!(ok && res.contains("Cox-Snell"), "{err} {res}");
    assert!(
        out.contains("Weibull accelerated failure time model of ln C: hours on 1 covariate(s): 20 rows, 17 failures")
            && out.contains("LifeReg1"),
        "{out}"
    );
    let (ok, out, err) = argos(&["analyze", "lifereg", file, "--y", "dose,hours,cens", "--distribution", "lognormal"]);
    assert!(ok && out.contains("lognormal accelerated"), "{err} {out}");
    let (ok, _, err) = argos(&["analyze", "lifereg", file, "--y", "dose,hours,cens", "--distribution", "normal"]);
    assert!(!ok && err.contains("--distribution"), "{err}");
    // Predicted percentiles (T437).
    let (ok, out, err) = argos(&[
        "analyze",
        "lifereg",
        file,
        "--y",
        "dose,hours,cens",
        "--percentiles",
        "5,50",
        "--at",
        "1",
        "--confidence",
        "90",
    ]);
    assert!(ok && out.contains("dose = 1 (given), 90 % intervals") && out.contains("5 %:"), "{err} {out}");
    // Several settings at once (T504).
    let (ok, out, err) =
        argos(&["analyze", "lifereg", file, "--y", "dose,hours,cens", "--at", "1", "--also-at", "2", "--also-at", "3"]);
    assert!(ok && out.contains("dose = 2 (given)") && out.contains("dose = 3 (given)"), "{err} {out}");
    // The percentile lives against the covariate (T509).
    let (ok, out, err) = argos(&["analyze", "lifereg", file, "--y", "dose,hours,cens", "--graph"]);
    assert!(ok && out.contains("against B: dose") && out.contains("dotted"), "{err} {out}");
    // T509: a second covariate chosen by name; the others stay at their means.
    let two = dir.join("lr2.csv");
    let mut text = String::from("id,dose,temp,hours,cens\n");
    for i in 0..20 {
        let dose = f64::from(i % 2);
        let temp = 10.0 + 5.0 * f64::from(i % 4);
        let hours = (2.0 - 0.8 * dose + 0.02 * temp + 0.3 * (f64::from(i) * 1.3).sin()).exp();
        text.push_str(&format!("{i},{dose},{temp},{hours},{}\n", i32::from(i % 7 == 3)));
    }
    std::fs::write(&two, text).unwrap();
    let two = two.to_str().unwrap();
    let (ok, out, err) =
        argos(&["analyze", "lifereg", two, "--y", "dose,temp,hours,cens", "--graph", "--graph-against", "temp"]);
    assert!(ok && out.contains("against C: temp") && out.contains("dotted"), "{err} {out}");
    let (ok, _, err) =
        argos(&["analyze", "lifereg", two, "--y", "dose,temp,hours,cens", "--graph", "--graph-against", "nope"]);
    assert!(!ok && err.contains("not one of the chosen covariates"), "{err}");
    let (ok, _, err) = argos(&["analyze", "lifereg", two, "--y", "dose,temp,hours,cens", "--graph-against", "temp"]);
    assert!(!ok && err.contains("--graph"), "{err}");
    // Failure windows (T515): the hours as exact windows give the same fit as uncensored times.
    let (ok, out, err) =
        argos(&["analyze", "lifereg", file, "--y", "dose,hours,hours", "--windows", "--percentiles", "50"]);
    assert!(ok && out.contains("exact, 0 right-") && out.contains("accelerated failure time"), "{err} {out}");
    let (ok, _, err) = argos(&["analyze", "lifereg", file, "--y", "dose,hours,cens", "--at", "1,2"]);
    assert!(!ok && err.contains("one value per covariate"), "{err}");
    // The probability plot of the Cox-Snell residuals (T532): the only graph, then a second one after the percentile graph.
    let one = dir.join("lr1.argos");
    let (ok, _, err) = argos(&[
        "analyze",
        "lifereg",
        file,
        "--y",
        "dose,hours,cens",
        "--residual-plot",
        "--save",
        one.to_str().unwrap(),
    ]);
    assert!(ok, "{err}");
    assert_eq!(argos_io::project_file::load(&one).unwrap().graphs().count(), 1);
    let two = dir.join("lr2.argos");
    let (ok, _, err) = argos(&[
        "analyze",
        "lifereg",
        file,
        "--y",
        "dose,hours,cens",
        "--graph",
        "--residual-plot",
        "--save",
        two.to_str().unwrap(),
    ]);
    assert!(ok, "{err}");
    assert_eq!(argos_io::project_file::load(&two).unwrap().graphs().count(), 2);
}

/// Turnbull's nonparametric estimate with arbitrary censoring (spec `statistics.md` section 53, T409).
#[test]
fn turnbull_estimate_runs_from_the_command_line() {
    let dir = scratch("turnbull");
    let path = dir.join("ic.csv");
    std::fs::write(&path, "id,start,stop,n\n1,,10,1\n2,10,20,2\n3,20,30,1\n4,5,5,1\n5,30,,1\n6,12,18,1\n7,8,15,1\n")
        .unwrap();
    let file = path.to_str().unwrap();
    let (ok, out, err) = argos(&["analyze", "turnbull", file, "--y", "start,stop"]);
    assert!(ok, "{err}");
    assert!(out.contains("Turnbull estimate") && out.contains("7 rows") && out.contains("Turnbull1"), "{out}");
    let (ok, out, err) = argos(&["analyze", "turnbull", file, "--y", "start,stop", "--confidence", "90", "--band"]);
    assert!(ok, "{err}");
    assert!(out.contains("90% limits") && out.contains("Survival SE"), "{out}");
    let (ok, out, err) = argos(&["analyze", "turnbull", file, "--y", "start,stop", "--limits", "loglog"]);
    assert!(ok && out.contains("log-log"), "{err} {out}");
    let (ok, out, err) = argos(&["analyze", "turnbull", file, "--y", "start,stop,n", "--frequency", "--no-graph"]);
    assert!(ok && out.contains("8 rows"), "{err} {out}");
    let (ok, _, err) = argos(&["analyze", "turnbull", file, "--y", "start"]);
    assert!(!ok && err.contains("two columns"), "{err}");
}

/// Distribution analysis with arbitrary censoring (spec `statistics.md` section 47, T384).
#[test]
fn distribution_analysis_with_arbitrary_censoring_runs_from_the_command_line() {
    let dir = scratch("lifedist_interval");
    let path = dir.join("ic.csv");
    std::fs::write(&path, "id,start,stop\n1,,10\n2,10,20\n3,20,30\n4,5,5\n5,30,\n6,12,18\n7,8,15\n").unwrap();
    let file = path.to_str().unwrap();
    let (ok, out, err) = argos(&["analyze", "lifedist-interval", file, "--y", "start,stop"]);
    assert!(ok, "{err}");
    assert!(
        out.contains("Weibull fit to 7 rows (1 exact, 1 right-, 1 left-, 4 interval-censored)")
            && out.contains("LifeInterval1"),
        "{out}"
    );
    let (ok, out, err) = argos(&[
        "analyze",
        "lifedist-interval",
        file,
        "--y",
        "start,stop",
        "--distribution",
        "exponential",
        "--no-graph",
    ]);
    assert!(ok && out.contains("exponential fit"), "{err} {out}");
    let (ok, _, err) = argos(&["analyze", "lifedist-interval", file, "--y", "start,stop", "--distribution", "gamma"]);
    assert!(!ok && err.contains("--distribution"), "{err}");
}

/// Distribution overview of right-censored data (spec `statistics.md` section 37, T366).
#[test]
fn distribution_overview_runs_from_the_command_line() {
    let dir = scratch("lifedist");
    let path = dir.join("life.csv");
    std::fs::write(&path, "id,t,c\n1,2,0\n2,4,0\n3,6,1\n4,8,0\n5,9,1\n").unwrap();
    let file = path.to_str().unwrap();
    let (ok, out, err) = argos(&["analyze", "lifedist", file, "--y", "t,c"]);
    assert!(ok, "{err}");
    assert!(
        out.contains("Weibull fit to 5 cases (3 failures, 2 right-censored)") && out.contains("LifeDist1"),
        "{out}"
    );
    let (ok, out, err) =
        argos(&["analyze", "lifedist", file, "--y", "t,c", "--distribution", "exponential", "--no-graph"]);
    assert!(ok && out.contains("Mean (theta) 9.66"), "{err} {out}");
    let (ok, _, err) = argos(&["analyze", "lifedist", file, "--y", "t,c", "--distribution", "gamma"]);
    assert!(!ok && err.contains("--distribution"), "{err}");
}

#[test]
fn distribution_overview_confidence_limits_of_the_percentiles_from_the_command_line() {
    // T366: --band draws the limits (its note says so); the level is in percent and must lie between 0 and 100.
    let dir = scratch("lifedist_band");
    let path = dir.join("life.csv");
    std::fs::write(&path, "id,t,c\n1,2,0\n2,4,0\n3,6,1\n4,8,0\n5,9,1\n").unwrap();
    let file = path.to_str().unwrap();
    let (ok, out, err) = argos(&["analyze", "lifedist", file, "--y", "t,c", "--band", "--confidence", "90"]);
    assert!(ok, "{err}");
    assert!(out.contains("Confidence limits of the percentile times at 90%"), "{out}");
    // The limit columns go to the exported sheet; without --band there are none.
    let csv = dir.join("band.csv");
    let (ok, _, err) = argos(&["analyze", "lifedist", file, "--y", "t,c", "--band", "--export", csv.to_str().unwrap()]);
    assert!(ok, "{err}");
    let header = std::fs::read_to_string(&csv).unwrap();
    assert!(header.contains("Lower limit (95%)") && header.contains("Percent failed (upper limit)"), "{header}");
    let (ok, out, _) = argos(&["analyze", "lifedist", file, "--y", "t,c"]);
    assert!(ok && !out.contains("Confidence limits"), "{out}");
    let (ok, _, err) = argos(&["analyze", "lifedist", file, "--y", "t,c", "--band", "--confidence", "100"]);
    assert!(!ok && err.contains("between 0 and 1"), "{err}");
}

/// Stability study (spec `statistics.md` section 38, T368).
#[test]
fn stability_study_runs_from_the_command_line() {
    let dir = scratch("stability");
    let path = dir.join("stab.csv");
    let mut text = String::from("t,assay,batch\n");
    for (b, start) in [(1, 100.0), (2, 100.0)] {
        for (i, t) in [0.0, 3.0, 6.0, 9.0, 12.0].iter().enumerate() {
            let wobble = if i % 2 == 0 { 0.1 } else { -0.1 } * f64::from(b);
            text.push_str(&format!("{t},{},{b}\n", start - 0.5 * t + wobble));
        }
    }
    std::fs::write(&path, text).unwrap();
    let file = path.to_str().unwrap();
    let (ok, out, err) = argos(&["analyze", "stability", file, "--y", "t,assay,batch", "--lsl", "90"]);
    assert!(ok, "{err}");
    assert!(
        out.contains("2 batch(es), 10 points; model: one line for all batches") && out.contains("Stability1"),
        "{out}"
    );
    let (ok, out, err) =
        argos(&["analyze", "stability", file, "--y", "t,assay", "--lsl", "90", "--usl", "110", "--no-graph"]);
    assert!(ok && out.contains("1 batch(es)") && out.contains("two-sided"), "{err} {out}");
    let (ok, _, err) = argos(&["analyze", "stability", file, "--y", "t,assay"]);
    assert!(!ok && err.contains("specification limit"), "{err}");
}

/// T759: a time column of dates counts days from the first date and prints the start and expiry dates.
#[test]
fn stability_study_with_dates_from_the_command_line() {
    let dir = scratch("stability-dates");
    let path = dir.join("stab.csv");
    let rows = [("01-15", 100.1), ("04-15", 99.0), ("07-14", 98.3), ("10-12", 97.2), ("12-31", 96.6)];
    let text: String = rows.iter().map(|(d, y)| format!("2025-{d},{y}\n")).collect();
    std::fs::write(&path, format!("date,assay\n{text}")).unwrap();
    let export = dir.join("out.csv");
    let (ok, out, err) = argos(&[
        "analyze",
        "stability",
        path.to_str().unwrap(),
        "--y",
        "date,assay",
        "--lsl",
        "95",
        "--usl",
        "105",
        "--export",
        export.to_str().unwrap(),
    ]);
    assert!(ok, "{err}");
    // scipy: the two-sided 95 % bound meets 95 at 457.4703 days, on 2026-04-17.
    let row = out.lines().find(|l| l.starts_with("All batches")).unwrap();
    assert!(row.contains("457.47") && row.contains("2025") && row.contains("2026"), "{out}");
    assert!(out.contains("Shelf life (days)") && !out.contains("24607"), "{out}");
    let sheet = std::fs::read_to_string(&export).unwrap();
    assert!(!sheet.contains("24607"), "the sheet holds dates: {sheet}");
}

/// Process capability (spec `statistics.md` section 36, T365).
#[test]
fn process_capability_runs_from_the_command_line() {
    let dir = scratch("capability");
    let path = dir.join("cap.csv");
    std::fs::write(&path, "i,v\n1,10\n2,12\n3,11\n4,13\n5,12\n6,14\n").unwrap();
    let file = path.to_str().unwrap();
    let (ok, out, err) = argos(&["analyze", "capability", file, "--y", "v", "--lsl", "5", "--usl", "20"]);
    assert!(ok, "{err}");
    assert!(
        out.contains("6 values, mean 12") && out.contains("moving range of 2") && out.contains("Capability1"),
        "{out}"
    );
    let (ok, out, err) =
        argos(&["analyze", "capability", file, "--y", "v", "--usl", "20", "--model", "weibull", "--no-graph"]);
    assert!(ok && out.contains("Weibull fit") && out.contains("Z-score method"), "{err} {out}");
    let (ok, _, err) = argos(&["analyze", "capability", file, "--y", "v"]);
    assert!(!ok && err.contains("specification limit"), "{err}");
    // Box-Cox (T419, section 36): fitted lambda, Cpm with a target.
    let args = ["analyze", "capability", file, "--y", "v", "--lsl", "5", "--usl", "20", "--model", "boxcox"];
    let (ok, out, err) = argos(&[&args[..], &["--cpm-target", "12", "--no-graph"]].concat());
    assert!(
        ok && out.contains("Box-Cox lambda") && out.contains("rounded to a multiple of 0.5") && out.contains("Cpm ="),
        "{err} {out}"
    );
    let (ok, out, err) = argos(&[&args[..], &["--lambda", "0.5"]].concat());
    assert!(ok && out.contains("lambda 0.5 (given)"), "{err} {out}");
    // Johnson (T461): too few values for a fit are refused with a reason.
    let (ok, _, err) = argos(&["analyze", "capability", file, "--y", "v", "--usl", "20", "--model", "johnson"]);
    assert!(!ok && err.contains("Johnson"), "{err}");
    // Intervals of Pp and Ppk (T425).
    let (ok, out, err) =
        argos(&["analyze", "capability", file, "--y", "v", "--lsl", "5", "--usl", "20", "--confidence", "90"]);
    assert!(
        ok && out.contains("90 % intervals")
            && out.contains("Ppk lower")
            && out.contains("Cpk lower")
            && out.contains("Within DF"),
        "{err} {out}"
    );
    let (ok, _, err) = argos(&["analyze", "capability", file, "--y", "v", "--usl", "20", "--confidence", "100"]);
    assert!(!ok && err.contains("confidence level"), "{err}");
    // The pooled within deviation (T523).
    let pooled = ["analyze", "capability", file, "--y", "v", "--lsl", "5", "--usl", "20", "--within", "pooled"];
    let (ok, out, err) = argos(&[&pooled[..], &["--subgroup", "2"]].concat());
    assert!(ok && out.contains("pooled deviation of subgroups of 2"), "{err} {out}");
    let (ok, _, err) = argos(&pooled);
    assert!(!ok && err.contains("--subgroup 2"), "{err}");
    // Subgroups from an ID column (T587).
    let grouped = dir.join("groups.csv");
    std::fs::write(
        &grouped,
        "v,g
10,a
12,a
11,a
13,b
12,b
14,c
13,c
12,c
",
    )
    .unwrap();
    let (ok, out, err) = argos(&[
        "analyze",
        "capability",
        grouped.to_str().unwrap(),
        "--y",
        "v,g",
        "--lsl",
        "5",
        "--usl",
        "20",
        "--subgroup-column",
    ]);
    assert!(ok && out.contains("subgroups of the ID column"), "{err} {out}");
    // S bar / c4 (T596).
    let (ok, out, err) = argos(
        &[&pooled[..3], &["--y", "v", "--lsl", "5", "--usl", "20", "--within", "sbar", "--subgroup", "2"]].concat(),
    );
    assert!(ok && out.contains("S bar / c4 of subgroups of 2"), "{err} {out}");
    // One-sided lower bounds (T525).
    let (ok, out, err) =
        argos(&["analyze", "capability", file, "--y", "v", "--lsl", "5", "--usl", "20", "--one-sided"]);
    assert!(ok && out.contains("bounds (one-sided"), "{err} {out}");
    let (ok, _, err) = argos(&["analyze", "capability", file, "--y", "v", "--usl", "20", "--lambda", "0.5"]);
    assert!(!ok && err.contains("--model boxcox"), "{err}");
    // T775: the further estimates and definitions.
    let base = ["analyze", "capability", file, "--y", "v", "--lsl", "5", "--usl", "20", "--no-graph"];
    for (more, want) in [
        (&["--within", "median", "--moving-range", "3"][..], "median moving range of 3 over d4"),
        (&["--within", "mssd", "--raw-within"], "within sigma 1.183 (root of the mean squared successive difference)"),
        (&["--subgroup", "3", "--within", "ranges"], "R bar / d2 of subgroups of 3"),
        (&["--subgroup", "2"], "pooled deviation of subgroups of 2 over c4"),
        (&["--subgroup", "2", "--between", "mssd"], "both together"),
        (&["--mean", "12.5", "--sigma", "1.25"], "Cpk 2, Ppk"),
        (&["--tolerance", "8", "--unbias-overall"], "/ 8 s"),
        (&["--cpm-target", "12"], "P value (mean = target)"),
        (&["--model", "weibull", "--nonnormal", "iso"], "percentile method (ISO)"),
        (&["--model", "boxcox", "--exact-lambda"], "(least deviation)"),
    ] {
        let (ok, out, err) = argos(&[&base[..], more].concat());
        assert!(ok && out.contains(want), "{more:?}: {err} {out}");
    }
    for (more, want) in [
        (&["--between", "ranges"][..], "needs 2 or more subgroups"),
        (&["--subgroup", "2", "--within", "mssd"], "for single values"),
        (&["--moving-range", "30"], "2 to 25"),
        (&["--tolerance", "0"], "above 0"),
        (&["--exact-lambda"], "--model boxcox"),
        (&["--within", "x"], "--within takes"),
        (&["--model", "weibull", "--sigma", "1"], "normal model"),
    ] {
        let (ok, _, err) = argos(&[&base[..], more].concat());
        assert!(!ok && err.contains(want), "{more:?}: {err}");
    }
}

/// Rare event charts (spec `statistics.md` section 35, T364).
#[test]
fn rare_event_charts_run_from_the_command_line() {
    let dir = scratch("rarechart");
    let path = dir.join("rare.csv");
    std::fs::write(&path, "n,g,t\n1,10,2\n2,25,4\n3,3,6\n4,40,8\n5,18,3\n6,300,5\n7,12,7\n").unwrap();
    let file = path.to_str().unwrap();
    let (ok, out, err) = argos(&["analyze", "rarechart", file, "--y", "g", "--limits", "sigma"]);
    assert!(ok, "{err}");
    assert!(
        out.contains("G chart of 7 values") && out.contains("point(s) 6 beyond") && out.contains("RareChart1"),
        "{out}"
    );
    let (ok, out, err) = argos(&[
        "analyze",
        "rarechart",
        file,
        "--y",
        "t",
        "--chart",
        "t",
        "--distribution",
        "exponential",
        "--no-graph",
    ]);
    assert!(ok && out.contains("T chart of 7 values (exponential mean 5)"), "{err} {out}");
    let (ok, _, err) = argos(&["analyze", "rarechart", file, "--y", "g", "--chart", "x"]);
    assert!(!ok && err.contains("--chart"), "{err}");
}

/// Control charts (spec `statistics.md` section 59, T792): subgroups from a column, the failed points as Origin lists
/// them, an attribute chart and the refusals.
#[test]
fn control_charts_run_from_the_command_line() {
    let dir = scratch("controlchart");
    let path = dir.join("nuts.csv");
    // Twelve days of four parts; days 9 to 12 are high.
    let mut text = String::from("day,size,defects,diameter\n");
    for day in 1..=12 {
        for k in 0..4 {
            let high = if day > 8 { 0.08 } else { 0.0 };
            let value = 21.0 + high + 0.01 * f64::from(k) - 0.015;
            text.push_str(&format!("{day},{},{},{value}\n", 100, (day + k) % 4));
        }
    }
    std::fs::write(&path, text).unwrap();
    let file = path.to_str().unwrap();
    let base = ["analyze", "controlchart", file, "--y", "diameter,day", "--subgroup-column"];
    let (ok, out, err) = argos(&[&base[..], &["--mean", "21", "--tests", "1,6"]].concat());
    assert!(ok, "{err}");
    assert!(
        out.contains("Xbar-R chart of 12 samples")
            && out.contains("TEST 1: 1 Point More Than 3 Standard Deviations From Center Line: 9-12")
            && out.contains("TEST 6: 4 Out of 5 Points")
            && out.contains("at least one historical parameter")
            && out.contains("ControlChart1"),
        "{out}"
    );
    let (ok, out, err) = argos(&[
        "analyze",
        "controlchart",
        file,
        "--y",
        "defects,size",
        "--subgroup-column",
        "--chart",
        "p",
        "--no-graph",
    ]);
    assert!(ok && out.contains("P chart of 48 samples"), "{err} {out}");
    for (more, want) in [
        (&["--chart", "x"][..], "--chart takes"),
        (&["--chart", "p"], "subgroup size"),
        (&["--chart", "i-mr", "--subgroup", "4"], "single values"),
        (&["--tests", "9"], "not one of the tests"),
        (&["--method", "mr", "--subgroup", "4"], "single values"),
        (&[], "subgroups of 2 or more"),
    ] {
        let (ok, _, err) = argos(&[&["analyze", "controlchart", file, "--y", "diameter"][..], more].concat());
        assert!(!ok && err.contains(want), "{more:?}: {err}");
    }
    // Negative numbers reach the check that says what is wrong with them.
    for (more, want) in [
        (&["--chart", "i", "--sigma", "-1"][..], "standard deviation must be above 0"),
        (&["--chart", "cusum", "--slack", "-1"], "slack k must be 0 or more"),
        (&["--chart", "cusum", "--h", "-1"], "h must be above 0"),
        (&["--chart", "cusum", "--fir", "-1"], "fast initial response must be 0 or more"),
        (&["--chart", "ewma", "--weight", "-1"], "weight must be above 0"),
        (&["--chart", "c", "--sigma", "5"], "historical sigma is for measurements"),
        (&["--chart", "i-mr", "--mr-length", "26"], "must be 2 to 25"),
    ] {
        let (ok, _, err) = argos(&[&["analyze", "controlchart", file, "--y", "diameter"][..], more].concat());
        assert!(!ok && err.contains(want), "{more:?}: {err}");
    }
    let (ok, _, err) = argos(&[&base[..], &["--chart", "i-mr"]].concat());
    assert!(!ok && err.contains("leave out the subgroup column"), "{err}");
    // Named twice, the column would be taken for the subgroups and leave no data.
    let twice = ["analyze", "controlchart", file, "--y", "diameter,diameter", "--subgroup-column", "--no-graph"];
    let (ok, out, err) = argos(&twice);
    assert!(!ok && err.contains("also a data column"), "{out} {err}");
    // A CUSUM with a target makes no use of a historical mean.
    let cusum = [&base[..], &["--chart", "cusum", "--mean", "21", "--no-graph"]].concat();
    let (ok, out, err) = argos(&cusum);
    assert!(ok && out.contains("at least one historical parameter"), "{err} {out}");
    let (ok, out, err) = argos(&[&cusum[..], &["--target", "21"]].concat());
    assert!(ok && !out.contains("historical parameter"), "{err} {out}");
}

/// Split-plot design and effects (spec `statistics.md` section 46, T382).
#[test]
fn split_plot_design_and_effects_run_from_the_command_line() {
    let dir = scratch("splitplot");
    let path = dir.join("sp.csv");
    let mut text = String::from("run,plot,heat,speed,feed,y\n");
    let mut run = 0;
    for (w, bump) in [0.3, -0.2, 0.1, -0.2].into_iter().enumerate() {
        let a = if w % 2 == 1 { 1.0 } else { -1.0 };
        for k in 0..4usize {
            let (b, c) = (if k & 1 == 1 { 1.0 } else { -1.0 }, if k & 2 == 2 { 1.0 } else { -1.0 });
            run += 1;
            let y = 5.0 + 2.0 * a + b + bump + 0.05 * (f64::from(run) * 1.7).sin();
            text.push_str(&format!("{run},{},{a},{b},{c},{y}\n", w + 1));
        }
    }
    std::fs::write(&path, text).unwrap();
    let file = path.to_str().unwrap();
    // Long names that are not also short names (the CLI matches short names A, B, C first).
    let (ok, out, err) = argos(&[
        "analyze",
        "split-plot-design",
        file,
        "--y",
        "y",
        "--whole-plot-factors",
        "2",
        "--subplot-factors",
        "1",
        "--no-randomize",
    ]);
    assert!(ok, "{err}");
    assert!(out.contains("hard-to-change factor(s) AB set once per whole plot (8 whole plots, 2 replicate(s)), 2 subplot runs in each; 16 runs"), "{out}");
    let (ok, out, err) = argos(&["analyze", "split-plot-effects", file, "--y", "plot,heat,speed,feed,y"]);
    assert!(ok && out.contains("16 runs in 4 whole plots") && out.contains("Whole-plot error: SS"), "{err} {out}");
    let (ok, _, err) =
        argos(&["analyze", "split-plot-effects", file, "--y", "plot,heat,speed,feed,y", "--whole-plot-factors", "2"]);
    assert!(!ok && err.contains("one level of each whole-plot factor"), "{err}");
}

/// Two-level factorial design and effects (spec `statistics.md` section 45, T380).
#[test]
fn factorial_design_and_effects_run_from_the_command_line() {
    let dir = scratch("factorial");
    let path = dir.join("f.csv");
    let mut text = String::from("a,b,c,y\n");
    for i in 0..8 {
        let (a, b, c) =
            (if i & 1 == 1 { 1 } else { -1 }, if i & 2 == 2 { 1 } else { -1 }, if i & 4 == 4 { 1 } else { -1 });
        text.push_str(&format!("{a},{b},{c},{}\n", 10.0 + 3.0 * f64::from(a) + 0.1 * (f64::from(i) * 1.3).sin()));
    }
    std::fs::write(&path, text).unwrap();
    let file = path.to_str().unwrap();
    let (ok, out, err) = argos(&[
        "analyze",
        "factorial-design",
        file,
        "--y",
        "y",
        "--factors",
        "5",
        "--fraction",
        "2",
        "--no-randomize",
    ]);
    assert!(ok, "{err}");
    assert!(
        out.contains("2^(5-2) fractional factorial: 8 runs") && out.contains("resolution 3, generators D = AB, E = AC"),
        "{out}"
    );
    let (ok, out, err) = argos(&["analyze", "factorial-effects", file, "--y", "a,b,c,y"]);
    assert!(ok && out.contains("8 runs, 6 term(s), 1 residual df"), "{err} {out}");
    // T380: --half-normal adds a half-normal plot with the active effects named, saved with the project.
    let project = dir.join("hn.argos");
    let (ok, _, err) = argos(&[
        "analyze",
        "factorial-effects",
        file,
        "--y",
        "a,b,c,y",
        "--half-normal",
        "--save",
        project.to_str().unwrap(),
    ]);
    assert!(ok, "{err}");
    let (ok, info, err) = argos(&["info", project.to_str().unwrap()]);
    assert!(ok, "{err}");
    assert!(info.contains("Absolute effect") && info.contains("Effect name") && info.contains("PSE line"), "{info}");
    assert!(info.contains("Graph1") && info.contains("Graph2"), "the effects graph and the half-normal plot: {info}");
    // Without the effects graph the half-normal plot is the new graph, and the message names it (T380).
    let alone = dir.join("alone.argos");
    let (ok, out, err) = argos(&[
        "analyze",
        "factorial-effects",
        file,
        "--y",
        "a,b,c,y",
        "--no-graph",
        "--half-normal",
        "--save",
        alone.to_str().unwrap(),
    ]);
    assert!(ok, "{err}");
    assert!(out.contains("; graph Graph1"), "{out}");
    let (ok, info, err) = argos(&["info", alone.to_str().unwrap()]);
    assert!(ok, "{err}");
    assert!(info.contains("Graph1") && !info.contains("Graph2"), "{info}");
    let (ok, _, err) = argos(&["analyze", "factorial-design", file, "--y", "y", "--factors", "9", "--fraction", "3"]);
    assert!(!ok && err.contains("no 2^(9-3) design"), "{err}");
}

/// Random forest (spec `statistics.md` section 44, T377).
#[test]
fn random_forest_runs_from_the_command_line() {
    let dir = scratch("randomforest");
    let path = dir.join("rf.csv");
    let mut text = String::from("a,b,kind,size\n");
    for i in 0..40 {
        let kind = if i % 10 >= 5 { "high" } else { "low" };
        text.push_str(&format!("{},{},{kind},{}\n", i % 10, (i * 7) % 5, 2 * (i % 10)));
    }
    std::fs::write(&path, text).unwrap();
    let file = path.to_str().unwrap();
    let (ok, out, err) = argos(&["analyze", "randomforest", file, "--y", "a,b,kind", "--trees", "20"]);
    assert!(ok, "{err}");
    assert!(
        out.contains("Classification forest of 20 trees on 40 complete rows (2 classes)")
            && out.contains("RandomForest1"),
        "{out}"
    );
    let (ok, out, err) = argos(&["analyze", "randomforest", file, "--y", "a,b,size", "--trees", "10", "--no-graph"]);
    assert!(ok && out.contains("Regression forest"), "{err} {out}");
    let (ok, _, err) = argos(&["analyze", "randomforest", file, "--y", "a,b,kind", "--task", "boosting"]);
    assert!(!ok && err.contains("--task"), "{err}");
    // Two rows with predictors and no class are predicted after the training rows, and not used to grow the forest.
    let with = dir.join("rf-predict.csv");
    let base = std::fs::read_to_string(&path).unwrap();
    std::fs::write(&with, format!("{base}9,3,,\n1,0,,\n")).unwrap();
    let (ok, out, err) =
        argos(&["analyze", "randomforest", with.to_str().unwrap(), "--y", "a,b,kind", "--trees", "20"]);
    assert!(ok && out.contains("on 40 complete rows (2 classes)"), "{err} {out}");
    assert!(out.contains("2 row(s) without a response are predicted at the end of the row list"), "{out}");
}

/// ARIMA forecast (spec `statistics.md` section 43, T376).
#[test]
fn arima_forecast_runs_from_the_command_line() {
    let dir = scratch("arima");
    let path = dir.join("ts.csv");
    std::fs::write(&path, "t,v\n0,0\n1,1\n2,3\n3,4\n4,6\n5,7\n6,9\n").unwrap();
    let file = path.to_str().unwrap();
    let (ok, out, err) = argos(&["analyze", "arima", file, "--y", "v", "--p", "0", "--d", "1", "--horizon", "2"]);
    assert!(ok, "{err}");
    assert!(
        out.contains("ARIMA(0,1,0) by conditional least squares: Constant (drift) 1.5") && out.contains("ARIMA1"),
        "{out}"
    );
    let (ok, out, err) =
        argos(&["analyze", "arima", file, "--y", "v", "--p", "1", "--d", "1", "--no-constant", "--no-graph"]);
    assert!(ok && out.contains("ARIMA(1,1,0)") && out.contains("AR 1"), "{err} {out}");
    let (ok, _, err) = argos(&["analyze", "arima", file, "--y", "v", "--p", "0", "--no-constant"]);
    assert!(!ok && err.contains("nothing to fit"), "{err}");
    // T495: exact maximum likelihood.
    let (ok, out, err) =
        argos(&["analyze", "arima", file, "--y", "v", "--p", "0", "--d", "1", "--method", "ml", "--no-graph"]);
    assert!(ok && out.contains("by exact maximum likelihood") && out.contains("Log-likelihood"), "{err} {out}");
    // Order by AIC and coefficient standard errors (T428).
    let (ok, out, err) = argos(&[
        "analyze",
        "arima",
        file,
        "--y",
        "v",
        "--d",
        "1",
        "--auto",
        "--max-p",
        "1",
        "--max-q",
        "1",
        "--no-graph",
    ]);
    assert!(ok && out.contains("the smallest AIC of p <= 1, q <= 1") && out.contains("Standard error"), "{err} {out}");
    // Seasonal ARIMA (T446): a quarterly series that repeats its season plus one each year.
    let sea = dir.join("sea.csv");
    let mut text = String::from("t,v\n");
    for i in 0..24 {
        text.push_str(&format!("{i},{}\n", [1.0, 5.0, 2.0, 8.0][i % 4] + (i / 4) as f64 + 0.01 * ((i * 7) % 5) as f64));
    }
    std::fs::write(&sea, text).unwrap();
    let sea = sea.to_str().unwrap();
    let (ok, out, err) = argos(&[
        "analyze",
        "arima",
        sea,
        "--y",
        "v",
        "--p",
        "0",
        "--sd",
        "1",
        "--sp",
        "1",
        "--period",
        "4",
        "--horizon",
        "4",
        "--no-graph",
    ]);
    assert!(ok && out.contains("ARIMA(0,0,0)(1,1,0)4") && out.contains("Seasonal AR 1"), "{err} {out}");
    let (ok, _, err) = argos(&["analyze", "arima", sea, "--y", "v", "--sp", "1"]);
    assert!(!ok && err.contains("seasonal period"), "{err}");
}

/// Exponential smoothing forecast (spec `statistics.md` section 42, T374).
#[test]
fn exponential_smoothing_forecast_runs_from_the_command_line() {
    let dir = scratch("forecast");
    let path = dir.join("ts.csv");
    let mut text = String::from("t,v\n");
    for i in 0..24 {
        text.push_str(&format!("{i},{}\n", 10.0 + 0.2 * f64::from(i) + [2.0, -1.0, 0.5, -1.5][i as usize % 4]));
    }
    std::fs::write(&path, text).unwrap();
    let file = path.to_str().unwrap();
    let (ok, out, err) =
        argos(&["analyze", "forecast", file, "--y", "v", "--model", "additive", "--period", "4", "--horizon", "4"]);
    assert!(ok, "{err}");
    assert!(
        out.contains("additive Holt-Winters smoothing, fitted alpha")
            && out.contains("4 forecast(s)")
            && out.contains("Forecast1"),
        "{out}"
    );
    let (ok, out, err) =
        argos(&["analyze", "forecast", file, "--y", "v", "--model", "simple", "--constants", "0.5", "--no-graph"]);
    assert!(ok && out.contains("simple smoothing, given alpha = 0.5"), "{err} {out}");
    // Estimated initial states (T528), also for the multiplicative season (T529).
    let (ok, out, err) = argos(&["analyze", "forecast", file, "--y", "v", "--initial", "estimated", "--no-graph"]);
    assert!(ok && out.contains("Initial states estimated"), "{err} {out}");
    let (ok, _, err) = argos(&[
        "analyze",
        "forecast",
        file,
        "--y",
        "v",
        "--model",
        "multiplicative",
        "--period",
        "4",
        "--initial",
        "estimated",
    ]);
    assert!(ok, "{err}");
    let (ok, _, err) = argos(&["analyze", "forecast", file, "--y", "v", "--constants", "0.5"]);
    assert!(!ok && err.contains("takes 2 constant"), "{err}");
    // Damped trend and prediction intervals (T427).
    let (ok, out, err) =
        argos(&["analyze", "forecast", file, "--y", "v", "--damped", "--confidence", "80", "--no-graph"]);
    assert!(ok && out.contains("damped (phi") && out.contains("80 % prediction intervals"), "{err} {out}");
    let (ok, out, err) = argos(&["analyze", "forecast", file, "--y", "v", "--phi", "0.9", "--no-graph"]);
    assert!(ok && out.contains("damped (phi 0.9)"), "{err} {out}");
    let (ok, _, err) = argos(&["analyze", "forecast", file, "--y", "v", "--model", "simple", "--damped"]);
    assert!(!ok && err.contains("damping factor"), "{err}");
    let (ok, _, err) = argos(&["analyze", "forecast", file, "--y", "v", "--confidence", "150"]);
    assert!(!ok && err.contains("between 0 and 100 % (got 150)"), "{err}");
    // The automatic model (T513).
    let (ok, out, err) =
        argos(&["analyze", "forecast", file, "--y", "v", "--model", "auto", "--period", "4", "--no-graph"]);
    assert!(ok && out.contains("(chosen by AIC)") && out.contains("models by AIC"), "{err} {out}");
    // T776: Origin's initial states and constants.
    let run = |more: &[&str]| argos(&[&["analyze", "forecast", file, "--y", "v", "--no-graph"], more].concat());
    let (ok, out, err) = run(&["--model", "simple", "--constants", "0.5", "--init-points", "4"]);
    assert!(ok && out.contains("from the first 4 values") && out.contains("MAPE"), "{err} {out}");
    let (ok, out, err) = run(&["--model", "simple", "--arima-constants"]);
    assert!(ok && out.contains("from the optimal ARIMA model alpha ="), "{err} {out}");
    let (ok, _, err) = run(&["--model", "additive", "--period", "4", "--arima-constants"]);
    assert!(!ok && err.contains("simple smoothing and Holt's"), "{err}");
    let (ok, _, err) = run(&["--model", "auto", "--period", "4", "--arima-constants"]);
    assert!(!ok && err.contains("not for a model chosen automatically"), "{err}");
    for initial in ["regression", "detrended"] {
        let c = ["--model", "additive", "--period", "4", "--constants", "0.2,0.1,0.3", "--initial", initial];
        let (ok, out, err) = run(&c);
        assert!(ok && out.contains("Initial states from"), "{err} {out}");
    }
    let (ok, _, err) = run(&["--model", "holt", "--initial", "detrended"]);
    assert!(!ok && err.contains("a model with a season"), "{err}");
}

/// A number of forecasts that no memory holds is refused by every time series tool (T776).
#[test]
fn absurd_numbers_of_forecasts_are_refused() {
    let dir = scratch("ts-horizon");
    let path = dir.join("ts.csv");
    let rows: String = (0..16).map(|i| format!("{i},{}\n", 10 + i + 3 * (i % 2))).collect();
    std::fs::write(&path, format!("t,v\n{rows}")).unwrap();
    let file = path.to_str().unwrap();
    for h in ["100001", "10000000000000", "18446744073709551615"] {
        for tool in [
            &["trend-analysis"][..],
            &["moving-average"],
            &["decompose", "--period", "2"],
            &["forecast", "--model", "holt"],
            &["arima"],
        ] {
            let (ok, _, err) = argos(&[&["analyze", tool[0], file, "--y", "v", "--horizon", h], &tool[1..]].concat());
            assert!(!ok && err.contains("at most 100000 steps"), "{tool:?} {h}: {err}");
        }
    }
}

/// Trend analysis and moving average smoothing (spec `statistics.md` sections 57 and 58, T776).
#[test]
fn trend_analysis_and_moving_averages_run_from_the_command_line() {
    let dir = scratch("timeseries");
    let path = dir.join("ts.csv");
    let text: String = (0..12).map(|i| format!("{},{}\n", 2000 + i, 100.0 * 1.1f64.powi(i))).collect();
    std::fs::write(&path, format!("year,v\n{text}")).unwrap();
    let file = path.to_str().unwrap();
    let (ok, out, err) =
        argos(&["analyze", "trend-analysis", file, "--y", "v", "--model", "exponential", "--horizon", "2"]);
    assert!(ok, "{err}");
    // An exact curve: B1 = 1.1, no error.
    assert!(out.contains("* 1.1^t") && out.contains("MSD 0;") && out.contains("TrendAnalysis1"), "{out}");
    assert!(out.contains("The fit is exact, so each standard error is 0"), "{out}");
    let (ok, out, err) = argos(&["analyze", "trend-analysis", file, "--y", "v", "--model", "quadratic", "--no-graph"]);
    assert!(ok && out.contains("quadratic trend y ="), "{err} {out}");
    let (ok, out, err) = argos(&["analyze", "moving-average", file, "--y", "v", "--length", "4", "--horizon", "3"]);
    assert!(ok && out.contains("moving average of 4 values") && out.contains("MASmooth1"), "{err} {out}");
    let (ok, out, err) = argos(&["analyze", "moving-average", file, "--y", "v", "--centre", "--no-graph"]);
    assert!(ok && out.contains("moving average of 3 values, centred"), "{err} {out}");
    let (ok, _, err) = argos(&["analyze", "moving-average", file, "--y", "v", "--length", "12"]);
    assert!(!ok && err.contains("at least 13"), "{err}");
}

/// Stationarity tests (spec `statistics.md` section 41, T372).
#[test]
fn stationarity_tests_run_from_the_command_line() {
    let dir = scratch("stationarity");
    let path = dir.join("ts.csv");
    let mut text = String::from("t,walk\n");
    let (mut st, mut y) = (7u64, 0.0);
    for i in 0..150 {
        st = st.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        y += (st >> 11) as f64 / (1u64 << 53) as f64 - 0.5;
        text.push_str(&format!("{i},{y}\n"));
    }
    std::fs::write(&path, text).unwrap();
    let file = path.to_str().unwrap();
    let (ok, out, err) = argos(&["analyze", "stationarity", file, "--y", "walk"]);
    assert!(ok, "{err}");
    assert!(out.contains("does not reject a unit root at 5%") && out.contains("Stationarity1"), "{out}");
    assert!(out.contains("(Prob = ") && out.contains("MacKinnon's (1994)"), "T497: {out}");
    let (ok, _, err) = argos(&["analyze", "stationarity", file, "--y", "walk", "--kpss-auto"]);
    assert!(ok, "{err}");
    let (ok, out, err) = argos(&[
        "analyze",
        "stationarity",
        file,
        "--y",
        "walk",
        "--adf-terms",
        "trend",
        "--adf-lags",
        "2",
        "--kpss-null",
        "trend",
    ]);
    assert!(ok && out.contains("with 2 lag(s)") && out.contains("trend stationarity"), "{err} {out}");
    let (ok, _, err) = argos(&["analyze", "stationarity", file, "--y", "walk", "--kpss-null", "drift"]);
    assert!(!ok && err.contains("--kpss-null"), "{err}");
    // T372: the Phillips-Perron row only with --pp; its lags need --pp.
    let (ok, out, err) = argos(&["analyze", "stationarity", file, "--y", "walk"]);
    assert!(ok && !out.contains("Phillips-Perron"), "off by default: {err} {out}");
    let (ok, out, err) = argos(&["analyze", "stationarity", file, "--y", "walk", "--pp", "--pp-lags", "3"]);
    assert!(ok && out.contains("Phillips-Perron") && out.contains("Z(rho) = "), "{err} {out}");
    assert!(out.contains("with 3 lag(s)"), "{out}");
    let (ok, _, err) = argos(&["analyze", "stationarity", file, "--y", "walk", "--pp-lags", "3"]);
    assert!(!ok && err.contains("--pp"), "{err}");
}

/// Seasonal decomposition (spec `statistics.md` section 40, T370).
#[test]
fn seasonal_decomposition_runs_from_the_command_line() {
    let dir = scratch("decompose");
    let path = dir.join("ts.csv");
    let pattern = [1.0, -2.0, 0.5, 0.5];
    let mut text = String::from("t,v\n");
    for i in 0..16 {
        text.push_str(&format!("{i},{}\n", 3.0 + 0.5 * f64::from(i) + pattern[i as usize % 4]));
    }
    std::fs::write(&path, text).unwrap();
    let file = path.to_str().unwrap();
    let (ok, out, err) = argos(&["analyze", "decompose", file, "--y", "v", "--period", "4"]);
    assert!(ok, "{err}");
    assert!(
        out.contains("additive decomposition with period 4; trend 2.5 + 0.5 t")
            && out.contains("seasonal indices from -2 to 1; MAPE 0 %, MAD 0, MSD 0.")
            && out.contains("v, Slope")
            && out.contains("Decompose1"),
        "{out}"
    );
    // T776: the classical method, a season without a trend and forecasts.
    let (ok, out, err) = argos(&["analyze", "decompose", file, "--y", "v", "--period", "4", "--method", "classical"]);
    assert!(ok && out.contains("additive decomposition with period 4; seasonal indices from -2 to 1"), "{err} {out}");
    let (ok, out, err) = argos(&[
        "analyze",
        "decompose",
        file,
        "--y",
        "v",
        "--period",
        "4",
        "--seasonal-only",
        "--horizon",
        "3",
        "--no-graph",
    ]);
    assert!(ok && out.contains("no trend, mean 6.75") && out.contains("3 forecast(s)"), "{err} {out}");
    let (ok, _, err) = argos(&["analyze", "decompose", file, "--y", "v", "--period", "4", "--stl", "--horizon", "3"]);
    assert!(!ok && err.contains("method line"), "{err}");
    let (ok, out, err) =
        argos(&["analyze", "decompose", file, "--y", "v", "--period", "4", "--model", "multiplicative", "--no-graph"]);
    assert!(ok && out.contains("multiplicative decomposition"), "{err} {out}");
    let (ok, _, err) = argos(&["analyze", "decompose", file, "--y", "v", "--period", "9"]);
    assert!(!ok && err.contains("two full periods"), "{err}");
    // T498: STL.
    let (ok, out, err) =
        argos(&["analyze", "decompose", file, "--y", "v", "--period", "4", "--stl", "--robust", "--no-graph"]);
    assert!(ok && out.contains("STL (seasonal smoother 7, trend 9, low-pass 5, robust)"), "{err} {out}");
    let (ok, _, err) =
        argos(&["analyze", "decompose", file, "--y", "v", "--period", "4", "--stl", "--stl-seasonal", "4"]);
    assert!(!ok && err.contains("odd and at least 3"), "{err}");
}

/// Autocorrelation (spec `statistics.md` section 34, T363).
#[test]
fn autocorrelation_runs_from_the_command_line() {
    let dir = scratch("acf");
    let path = dir.join("ts.csv");
    let mut text = String::from("t,v\n");
    for i in 0..50 {
        text.push_str(&format!("{i},{}\n", if i % 2 == 0 { 1.0 } else { -1.0 } + 0.01 * f64::from(i)));
    }
    std::fs::write(&path, text).unwrap();
    let file = path.to_str().unwrap();
    let (ok, out, err) = argos(&["analyze", "acf", file, "--y", "v"]);
    assert!(ok, "{err}");
    assert!(out.contains("50 values, lags 1 to 16") && out.contains("ACF1"), "{out}");
    let (ok, out, err) =
        argos(&["analyze", "acf", file, "--y", "v", "--lags", "4", "--confidence", "99", "--no-graph"]);
    assert!(ok && out.contains("lags 1 to 4") && out.contains("99%"), "{err} {out}");
    let (ok, _, err) = argos(&["analyze", "acf", file, "--y", "v", "--lags", "60"]);
    assert!(!ok && err.contains("too few"), "{err}");
}

/// Binned scatter (spec `statistics.md` section 31, T356).
#[test]
fn binned_scatter_runs_from_the_command_line() {
    let dir = scratch("binscatter");
    let path = dir.join("bs.csv");
    let mut text = String::from("x,y\n");
    for i in 0..30 {
        text.push_str(&format!("{i},{}\n", i % 3));
    }
    std::fs::write(&path, text).unwrap();
    let file = path.to_str().unwrap();
    let (ok, out, err) = argos(&["analyze", "binscatter", file, "--y", "y", "--bins", "5"]);
    assert!(ok, "{err}");
    assert!(out.contains("5 bins of 30 points") && out.contains("BinScatter1"), "{out}");
    let (ok, out, err) =
        argos(&["analyze", "binscatter", file, "--y", "y", "--bins", "3", "--equal-width", "--no-graph"]);
    assert!(ok && out.contains("equal width"), "{err} {out}");
    let (ok, _, err) = argos(&["analyze", "binscatter", file, "--y", "y", "--bins", "0"]);
    assert!(!ok && err.contains("--bins"), "{err}");
    // T501: bins of a width, error bars and the line.
    let (ok, out, err) = argos(&["analyze", "binscatter", file, "--y", "y", "--width", "10", "--error", "ci", "--fit"]);
    assert!(ok && out.contains("wide from multiples of 10") && out.contains("95% confidence interval"), "{err} {out}");
    assert!(out.contains("least-squares line of the data"), "{out}");
}

/// Change point analysis (spec `statistics.md` section 30, T346): each --y column is a series.
#[test]
fn change_point_analysis_runs_from_the_command_line() {
    let dir = scratch("changepoint");
    let path = dir.join("cp.csv");
    let mut text = String::from("t,v\n");
    for i in 0..60 {
        let level = if i < 25 { 1.0 } else { 6.0 };
        text.push_str(&format!("{i},{}\n", level + 0.2 * (f64::from(i * i) * 0.77).sin()));
    }
    std::fs::write(&path, text).unwrap();
    let file = path.to_str().unwrap();
    let (ok, out, err) = argos(&["analyze", "changepoint", file, "--y", "v"]);
    assert!(ok, "{err}");
    assert!(out.contains("1 change point(s)") && out.contains("= 25") && out.contains("ChangePoint1"), "{out}");
    let (ok, out, err) =
        argos(&["analyze", "changepoint", file, "--y", "v", "--change", "meanvar", "--penalty", "30", "--no-graph"]);
    assert!(ok && out.contains("penalty 30 per change"), "{err} {out}");
    let (ok, _, err) = argos(&["analyze", "changepoint", file, "--y", "v", "--penalty", "huge"]);
    assert!(!ok && err.contains("--penalty"), "{err}");
    let (ok, _, err) = argos(&["analyze", "changepoint", file, "--y", "v", "--change", "slope"]);
    assert!(!ok && err.contains("--change"), "{err}");
}

/// ROC curve (spec `statistics.md` section 19): the --y columns are the test variables, the state column last.
#[test]
fn roc_curve_runs_from_the_command_line() {
    let dir = scratch("roc");
    let path = dir.join("marker.csv");
    std::fs::write(&path, "score,state\n3,yes\n4,yes\n5,yes\n1,no\n2,no\n4,no\n").unwrap();
    let file = path.to_str().unwrap();
    let (ok, out, err) = argos(&["analyze", "roc", file, "--y", "score,state", "--positive", "yes"]);
    assert!(ok, "{err}");
    assert!(
        out.contains("Area") && out.contains("0.8333") && out.contains("ROC1") && out.contains("as Origin's"),
        "{out}"
    );
    let (ok, out, err) = argos(&[
        "analyze",
        "roc",
        file,
        "--y",
        "score,state",
        "--positive",
        "yes",
        "--lower-is-positive",
        "--no-graph",
    ]);
    assert!(ok, "{err}");
    assert!(out.contains("lower test values") && out.contains("0.1667"), "{out}");
    let (ok, _, err) = argos(&["analyze", "roc", file, "--y", "score,state", "--positive", "maybe"]);
    assert!(!ok && err.contains("one state"), "{err}");
    let (ok, _, err) = argos(&["analyze", "roc", file, "--y", "score"]);
    assert!(!ok && err.contains("at least two columns"), "{err}");
}

/// Kaplan-Meier estimator (spec `statistics.md` section 20): time, censor and group columns.
#[test]
fn kaplan_meier_runs_from_the_command_line() {
    let dir = scratch("kaplan");
    let path = dir.join("surv.csv");
    // Origin's measured example, `tools/origin-ref/kaplan-suite1.lines.txt`: 14 cases, 4 censored (1), two groups.
    std::fs::write(
        &path,
        "time,censor,group\n3,0,1\n5,0,2\n5,1,1\n6,0,2\n8,0,1\n8,0,2\n9,1,2\n12,0,1\n12,0,2\n15,1,1\n17,0,2\n20,0,1\n22,1,2\n25,0,1\n",
    )
    .unwrap();
    let file = path.to_str().unwrap();
    let (ok, out, err) = argos(&["analyze", "kaplan-meier", file, "--y", "time,censor"]);
    assert!(ok, "{err}");
    assert!(out.contains("KaplanMeier1") && out.contains("14.10"), "{out}");
    // Log-log limits of the curve (T531).
    let (ok, _, err) = argos(&["analyze", "kaplan-meier", file, "--y", "time,censor", "--band", "--loglog"]);
    assert!(ok, "{err}");
    let (ok, out, err) =
        argos(&["analyze", "kaplan-meier", file, "--y", "time,censor,group", "--log-rank", "--breslow", "--no-graph"]);
    assert!(ok, "{err}");
    assert!(out.contains("Log-rank test: chi-square 0.2542") && out.contains("Breslow test"), "{out}");
    let (ok, _, err) = argos(&["analyze", "kaplan-meier", file, "--y", "time"]);
    assert!(!ok && err.contains("two or three columns"), "{err}");
    // A frequency column last counts each row that often (T429): the same output as the copied rows.
    let freq = dir.join("freq.csv");
    std::fs::write(
        &freq,
        "time,censor,group,n\n3,0,1,1\n5,0,2,1\n5,1,1,2\n6,0,2,1\n8,0,1,1\n8,0,2,3\n9,1,2,1\n12,0,1,1\n",
    )
    .unwrap();
    let dup = dir.join("dup.csv");
    std::fs::write(
        &dup,
        "time,censor,group\n3,0,1\n5,0,2\n5,1,1\n5,1,1\n6,0,2\n8,0,1\n8,0,2\n8,0,2\n8,0,2\n9,1,2\n12,0,1\n",
    )
    .unwrap();
    let run = |f: &std::path::Path, y: &str, extra: &[&str]| {
        let (ok, out, err) =
            argos(&[&["analyze", "kaplan-meier", f.to_str().unwrap(), "--y", y, "--no-graph"], extra].concat());
        assert!(ok, "{err}");
        out.lines().filter(|l| l.contains("Log-rank")).map(str::to_string).collect::<Vec<_>>()
    };
    assert_eq!(
        run(&freq, "time,censor,group,n", &["--frequency", "--log-rank"]),
        run(&dup, "time,censor,group", &["--log-rank"])
    );
    let (ok, out, err) =
        argos(&["analyze", "cox", freq.to_str().unwrap(), "--y", "group,time,censor,n", "--frequency", "--no-graph"]);
    assert!(ok && out.contains("11 cases"), "{err} {out}");
}

/// Survival and ROC options (spec `statistics.md` sections 19 and 20, T797).
#[test]
fn survival_and_roc_options_run_from_the_command_line() {
    let dir = scratch("survopt");
    let path = dir.join("s.csv");
    std::fs::write(
        &path,
        "time,censor,group\n3,0,1\n5,0,1\n8,0,1\n12,2,1\n15,0,2\n21,0,2\n30,0,2\n34,2,2\n40,0,3\n55,9,3\n60,0,3\n61,0,3\n",
    )
    .unwrap();
    let file = path.to_str().unwrap();
    let (ok, out, err) = argos(&[
        "analyze",
        "kaplan-meier",
        file,
        "--y",
        "time,censor,group",
        "--censor",
        "2,9",
        "--log-rank",
        "--pairwise",
        "--one-minus",
        "--hazard",
        "--log-survival",
    ]);
    assert!(ok, "{err}");
    assert!(out.contains("1 and 2, Log-rank test") && out.contains("not corrected"), "{out}");
    let (ok, out, err) =
        argos(&["analyze", "weibull-fit", file, "--y", "time,censor", "--censor", "2,9", "--covariance", "--hazard"]);
    assert!(ok, "{err}");
    assert!(out.contains("Weibull Shape") && out.contains("3 censored"), "{out}");
    let (ok, _, err) = argos(&["analyze", "weibull-fit", file, "--y", "time"]);
    assert!(!ok && err.contains("two columns"), "{err}");
    // A refusal for too few failures says how many are needed.
    let one = dir.join("one.csv");
    std::fs::write(&one, "time,censor\n3,0\n5,2\n").unwrap();
    let (ok, _, err) = argos(&["analyze", "weibull-fit", one.to_str().unwrap(), "--y", "time,censor", "--censor", "2"]);
    assert!(!ok && err.contains("1 failure(s)") && err.contains("at least 2 are needed"), "{err}");

    let marker = dir.join("m.csv");
    std::fs::write(&marker, "score,state\n3,1\n4,1\n5,1\n1,0\n2,0\n4,0\n").unwrap();
    let marker = marker.to_str().unwrap();
    let roc = |extra: &[&str]| {
        let (ok, out, err) = argos(&[&["analyze", "roc", marker, "--y", "score,state", "--no-graph"], extra].concat());
        assert!(ok, "{err}");
        out
    };
    assert!(roc(&[]).contains("best cut-off 3.5"), "{}", roc(&[]));
    assert!(roc(&["--cutpoint", "youden"]).contains("best cut-off 2.5"));
    assert!(roc(&["--speed", "--mark-cutpoint"]).contains("Speed Mode"));
}

/// Graphical summary (spec `statistics.md` section 22): grouped input gives a table block and a graph per group.
#[test]
fn graphsummary_runs_from_the_command_line() {
    let dir = scratch("gsum");
    let path = dir.join("gs.csv");
    let mut text = String::from("value,other,grp\n");
    for i in 0..30 {
        let v = 10.0 + (f64::from(i) * 1.3).sin() * 3.0 + f64::from(i) * 0.1;
        text.push_str(&format!("{v:.4},{},{}\n", v * 2.0, if i % 3 == 0 { "ctl" } else { "trt" }));
    }
    std::fs::write(&path, text).unwrap();
    let file = path.to_str().unwrap();
    let tsv = dir.join("out.tsv");
    let (ok, out, err) = argos(&[
        "analyze",
        "graphsummary",
        file,
        "--y",
        "value",
        "--groups",
        "grp",
        "--level",
        "90",
        "--export",
        tsv.to_str().unwrap(),
    ]);
    assert!(ok, "{err}");
    assert!(out.contains("GraphSummary1") && out.contains("graphs"), "{out}");
    let exported = std::fs::read_to_string(&tsv).unwrap();
    for needle in ["Description Statistics", "90% Confidence Intervals", "Normality Test", "ctl", "trt", "A-Squared"] {
        assert!(exported.contains(needle), "{needle} missing in {exported}");
    }
    let (ok, _, err) = argos(&["analyze", "graphsummary", file, "--y", "value", "--arrangement", "per-group"]);
    assert!(ok, "{err}");
    let (ok, _, err) = argos(&["analyze", "graphsummary", file, "--y", "value", "--arrangement", "nonsense"]);
    assert!(!ok && err.contains("--arrangement"), "{err}");
    let (ok, _, err) = argos(&["analyze", "graphsummary", file, "--y", "value", "--level", "120"]);
    assert!(!ok && err.contains("between 0 and 100"), "{err}");
}

/// T794: the three arrangements from the command line. Two variables and three groups of unequal size make the
/// graphs; each arrangement is saved to a project and `info` lists its graphs by name.
#[test]
fn graphsummary_arrangements_make_their_graphs_from_the_command_line() {
    let dir = scratch("gsum_arr");
    let path = dir.join("grid.csv");
    let mut text = String::from("Height,Mass,Lot\n");
    let height: [&[f64]; 3] = [
        &[12.1, 14.3, 11.8, 13.0, 15.2, 12.7, 13.9],
        &[10.4, 9.8, 11.1, 10.9],
        &[16.0, 15.2, 14.8, 17.1, 15.9, 16.4, 14.1],
    ];
    let mass: [&[f64]; 3] =
        [&[3.1, 2.8, 3.5, 3.0, 2.9, 3.3, 3.2], &[4.4, 4.1, 3.9, 4.6], &[5.2, 5.0, 4.8, 5.6, 5.1, 4.9, 5.4]];
    for (g, lot) in ["a", "b", "c"].iter().enumerate() {
        for (h, m) in height[g].iter().zip(mass[g].iter()) {
            text.push_str(&format!("{h},{m},{lot}\n"));
        }
    }
    std::fs::write(&path, text).unwrap();
    let file = path.to_str().unwrap();
    let cases = [
        ("per-variable", vec!["Height", "Mass"]),
        ("per-group", vec!["Lot=a", "Lot=b", "Lot=c"]),
        ("all-in-one", vec!["Graphical Summary"]),
    ];
    for (word, names) in cases {
        let project = dir.join(format!("{word}.argos"));
        let (ok, _, err) = argos(&[
            "analyze",
            "graphsummary",
            file,
            "--y",
            "Height,Mass",
            "--groups",
            "Lot",
            "--arrangement",
            word,
            "--save",
            project.to_str().unwrap(),
        ]);
        assert!(ok, "{word}: {err}");
        let (ok, info, err) = argos(&["info", project.to_str().unwrap()]);
        assert!(ok, "{err}");
        for name in names {
            assert!(info.contains(name), "{word}: graph {name} missing in {info}");
        }
    }
    // A wrong option is refused with the words it takes.
    let (ok, _, err) = argos(&["analyze", "graphsummary", file, "--y", "Height", "--arrangement", "per-row"]);
    assert!(!ok && err.contains("--arrangement") && err.contains("all-in-one"), "{err}");
}

/// K-means cluster analysis (spec `statistics.md` section 18): Origin's measured 12-case example in two variables.
#[test]
fn kmeans_runs_from_the_command_line() {
    let dir = scratch("kmeans");
    let path = dir.join("points.csv");
    std::fs::write(&path, "a,b\n1,1\n1.5,2\n3,4\n5,7\n3.5,5\n4.5,5\n3.5,4.5\n6,8\n7.5,7\n8,9\n7,6.5\n9,8.5\n").unwrap();
    let file = path.to_str().unwrap();
    let (ok, out, err) = argos(&["analyze", "kmeans", file, "--y", "a,b", "--clusters", "2"]);
    assert!(ok, "{err}");
    // Origin: two clusters of six, sums of squares 23.0417 and 15.0417.
    assert!(out.contains("KMeans1") && out.contains("23.04") && out.contains("15.04"), "{out}");
    let (ok, out, err) =
        argos(&["analyze", "kmeans", file, "--y", "a,b", "--clusters", "3", "--no-graph", "--no-anova"]);
    assert!(ok, "{err}");
    assert!(out.contains("Cluster 3: 4 cases"), "{out}");
    let (ok, _, err) = argos(&["analyze", "kmeans", file, "--y", "a,b", "--clusters", "20"]);
    assert!(!ok && err.contains("cannot be made"), "{err}");
}

/// Four groups in columns, the third and fourth clearly apart from the first two.
fn four_groups_file(dir: &Path) -> PathBuf {
    let path = dir.join("groups.csv");
    std::fs::write(
        &path,
        "A,B,C,D\n9.1,10.0,13.2,17.9\n10.2,11.1,14.1,18.8\n9.7,10.4,13.8,19.4\n10.9,11.6,15.0,18.1\n9.4,10.3,14.4,17.2\n",
    )
    .unwrap();
    path
}

#[test]
fn anova_comparison_plot_writes_an_svg_with_brackets_and_labels() {
    let dir = scratch("comparison-plot");
    let data = four_groups_file(&dir);
    let out = dir.join("plot.svg");
    let (ok, stdout, stderr) = argos(&[
        "analyze",
        "anova",
        data.to_str().unwrap(),
        "--y",
        "A,B,C,D",
        "--comparison-plot",
        out.to_str().unwrap(),
    ]);
    assert!(ok, "stderr: {stderr}");
    assert!(stdout.contains("multiple comparisons plot"), "{stdout}");
    let svg = std::fs::read_to_string(&out).unwrap();
    // Four category labels and asterisk labels of the significant pairs (Tukey: 5 of 6 are below 0.05).
    for name in ["A", "B", "C", "D"] {
        assert!(svg.contains(&format!(">{name}<")), "{name}");
    }
    assert!(svg.matches(">****<").count() >= 3, "{svg}");
    // P-value labels and all pairs, as a box plot.
    let all = dir.join("all.svg");
    let (ok, _, stderr) = argos(&[
        "analyze",
        "anova",
        data.to_str().unwrap(),
        "--y",
        "A,B,C,D",
        "--comparison-plot",
        all.to_str().unwrap(),
        "--plot-type",
        "box",
        "--labels",
        "p-values",
        "--all-pairs",
    ]);
    assert!(ok, "stderr: {stderr}");
    let svg = std::fs::read_to_string(&all).unwrap();
    assert!(svg.matches(">p ").count() + svg.matches("p = ").count() + svg.matches("p &lt; ").count() >= 6, "{svg}");
}

/// The two-way ANOVA's multiple comparisons plot of one factor (T520).
#[test]
fn anova2_comparison_plot_of_a_chosen_factor() {
    let dir = scratch("comparison-anova2");
    let data = dir.join("design.csv");
    let mut text = String::from(
        "dose,strain,y
",
    );
    for (i, dose) in ["0", "10", "20"].iter().enumerate() {
        for (j, strain) in ["wild", "mutant"].iter().enumerate() {
            for k in 0..3 {
                let v = 5.0 + 4.0 * i as f64 + 0.8 * j as f64 + [0.3, -0.2, 0.1][k] * (1.0 + i as f64);
                text.push_str(&format!(
                    "{dose},{strain},{v}
"
                ));
            }
        }
    }
    std::fs::write(&data, text).unwrap();
    let out = dir.join("b.svg");
    let file = data.to_str().unwrap();
    let (ok, stdout, stderr) = argos(&[
        "analyze",
        "anova2",
        file,
        "--y",
        "dose,strain,y",
        "--comparison-plot",
        out.to_str().unwrap(),
        "--factor",
        "b",
        "--all-pairs",
    ]);
    assert!(ok, "stderr: {stderr}");
    assert!(stdout.contains("multiple comparisons plot"), "{stdout}");
    let svg = std::fs::read_to_string(&out).unwrap();
    assert!(svg.contains(">wild<") && svg.contains(">mutant<"), "{svg}");
    let (ok, _, stderr) = argos(&[
        "analyze",
        "anova2",
        file,
        "--y",
        "dose,strain,y",
        "--no-interaction",
        "--comparison-plot",
        out.to_str().unwrap(),
        "--factor",
        "cells",
    ]);
    assert!(!ok && stderr.contains("interaction"), "{stderr}");
    let (ok, _, stderr) = argos(&[
        "analyze",
        "ttest",
        file,
        "--y",
        "y",
        "--test",
        "one-sample",
        "--comparison-plot",
        out.to_str().unwrap(),
        "--factor",
        "b",
    ]);
    assert!(!ok && stderr.contains("anova2"), "{stderr}");
}

#[test]
fn ttest_comparison_plot_and_the_refusals() {
    let dir = scratch("comparison-ttest");
    let data = four_groups_file(&dir);
    let out = dir.join("t.svg");
    let (ok, _, stderr) = argos(&[
        "analyze",
        "ttest",
        data.to_str().unwrap(),
        "--y",
        "A,D",
        "--comparison-plot",
        out.to_str().unwrap(),
        "--error-bar",
        "ci95",
        "--plot-type",
        "scatter",
    ]);
    assert!(ok, "stderr: {stderr}");
    assert!(std::fs::read_to_string(&out).unwrap().contains(">****<"));
    let (ok, _, stderr) = argos(&[
        "analyze",
        "ttest",
        data.to_str().unwrap(),
        "--y",
        "A,D",
        "--test",
        "paired",
        "--comparison-plot",
        out.to_str().unwrap(),
        "--plot-type",
        "scatter",
    ]);
    assert!(ok, "stderr: {stderr}");
    // A one-sample test gives a significance plot (T519): one mark per column, no bracket.
    let one = dir.join("one.svg");
    let (ok, stdout, stderr) = argos(&[
        "analyze",
        "ttest",
        data.to_str().unwrap(),
        "--y",
        "A,D",
        "--test",
        "one-sample",
        "--mean",
        "10",
        "--comparison-plot",
        one.to_str().unwrap(),
        "--all-pairs",
    ]);
    assert!(ok, "stderr: {stderr}");
    assert!(stdout.contains("significance plot"), "{stdout}");
    let svg = std::fs::read_to_string(&one).unwrap();
    assert!(svg.contains(">A<") && svg.contains(">D<"), "{svg}");
    let (ok, _, stderr) = argos(&[
        "analyze",
        "anova",
        data.to_str().unwrap(),
        "--y",
        "A,B",
        "--comparison",
        "none",
        "--comparison-plot",
        out.to_str().unwrap(),
    ]);
    assert!(!ok && stderr.contains("means comparison"), "{stderr}");
}

#[test]
fn partial_corr_reproduces_an_origin_run_and_explains_its_refusals() {
    let dir = scratch("partial-corr");
    let file = dir.join("pc.csv");
    // The 20 rows of the Origin run with two controlling variables: r = 0.3195, p = 0.19622, df = 16.
    std::fs::write(
        &file,
        "a,b,c,d
0.632,4.903,-1.224,0.095
2.929,7.068,0.378,0.145
2.723,8.643,0.995,-0.345
1.709,5.173,-0.513,-0.062
0.907,4.698,-1.329,0.273
1.646,5.831,-0.066,0.692
3.531,6.826,0.478,1.097
2.656,7.268,1.098,0.21
1.02,5.578,-1.216,-1.79
0.775,3.524,-1.293,0.702
2.334,6.63,0.706,-1.42
2.373,6.334,0.474,-0.171
3.316,9.095,1.534,-1.474
2.562,8.275,0.982,0.002
2.13,7.155,-0.102,-0.779
1.767,6.4,-0.274,0.214
7.435,9.746,2.571,3.3
2.119,6.412,-0.289,-0.049
1.819,5.007,-0.785,0.842
-0.479,5.129,-1.138,-1.323
",
    )
    .unwrap();
    let file = file.to_str().unwrap();
    let (ok, out, err) =
        argos(&["analyze", "partial-corr", file, "--y", "a,b", "--control", "c,d", "--show-significance"]);
    assert!(ok, "{err}");
    assert!(
        out.contains("0.319499") && out.contains("0.196219") && out.contains("Controlling variables: c, d"),
        "{out}"
    );
    assert!(out.contains("Two-tailed test of significance is used.") && out.contains("PartialCorr1"), "{out}");
    let (ok, out, err) =
        argos(&["analyze", "partial-corr", file, "--y", "a,b", "--control", "c", "--one-tailed", "--flag-significant"]);
    assert!(ok, "{err}");
    assert!(out.contains("One-tailed test of significance is used."), "{out}");

    // A control is required, a variable cannot control itself, an X range has nothing to limit.
    let (ok, _, err) = argos(&["analyze", "partial-corr", file, "--y", "a,b"]);
    assert!(!ok && err.contains("--control"), "{err}");
    let (ok, _, err) = argos(&["analyze", "partial-corr", file, "--y", "a,b", "--control", "b"]);
    assert!(!ok && err.contains("both a variable and a controlling variable"), "{err}");
    let (ok, _, err) = argos(&["analyze", "partial-corr", file, "--y", "a,b", "--control", "c", "--x-range", "1:3"]);
    assert!(!ok, "{err}");
}

#[test]
fn anova3_reports_origins_type_three_table_and_options() {
    let dir = scratch("anova3");
    let file = dir.join("a3.csv");
    // The balanced 2 x 3 x 2 design of the Origin run (24 numbers): A has F = 43.28302, p = 2.61651E-5.
    std::fs::write(
        &file,
        "a,b,c,y
lo,b1,c1,15.814
lo,b2,c2,15.4569
hi,b1,c2,17.6589
hi,b3,c1,16.2762
lo,b2,c1,14.8436
lo,b3,c2,15.9664
hi,b2,c2,20.2379
lo,b1,c1,16.4812
lo,b3,c1,14.5347
hi,b1,c2,17.82
hi,b3,c2,15.9952
lo,b2,c1,13.867
hi,b1,c1,17.812
hi,b2,c2,20.4605
lo,b1,c2,17.4733
lo,b3,c1,15.7478
hi,b2,c1,16.2572
hi,b3,c2,15.4057
lo,b2,c2,14.5925
hi,b1,c1,16.4532
hi,b3,c1,17.6181
lo,b1,c2,16.3418
lo,b3,c2,16.499
hi,b2,c1,17.66
",
    )
    .unwrap();
    let file = file.to_str().unwrap();
    let export = dir.join("a3-out.csv");
    let (ok, out, err) = argos(&[
        "analyze",
        "anova3",
        file,
        "--y",
        "a,b,c,y",
        "--levene",
        "--power",
        "--power-sizes",
        "50,100",
        "--comparison",
        "tukey,bonferroni",
        "--export",
        export.to_str().unwrap(),
    ]);
    assert!(ok, "{err}");
    assert!(
        out.contains("20.234") && out.contains("43.283") && out.contains("a*b*c") && out.contains("Model"),
        "{out}"
    );
    assert!(out.contains("type III") && out.contains("ANOVA3Way1"), "{out}");
    assert!(out.contains("Tukey means comparison") && out.contains("Bonferroni means comparison"), "{out}");
    assert!(out.contains("Levene's test"), "{out}");
    let exported = std::fs::read_to_string(&export).unwrap();
    assert!(exported.contains("Sum of Squares") && exported.contains("a: lo"), "{exported}");

    // Interactions can be left out; the F tests then use the pooled error.
    let (ok, out, err) =
        argos(&["analyze", "anova3", file, "--y", "a,b,c,y", "--no-abc", "--no-ac", "--comparison", "none"]);
    assert!(ok, "{err}");
    assert!(!out.contains("a*b*c") && !out.contains("a*c") && out.contains("a*b"), "{out}");

    // Three columns are too few, Dunnett is not offered, an X range has nothing to limit.
    let (ok, _, err) = argos(&["analyze", "anova3", file, "--y", "a,b,y"]);
    assert!(!ok && err.contains("FACTOR_A,FACTOR_B,FACTOR_C,DATA"), "{err}");
    let (ok, _, err) = argos(&["analyze", "anova3", file, "--y", "a,b,c,y", "--comparison", "dunnett"]);
    assert!(!ok && err.contains("Dunnett"), "{err}");
    let (ok, _, err) = argos(&["analyze", "anova3", file, "--y", "a,b,c,y", "--x-range", "1:3"]);
    assert!(!ok, "{err}");
}

/// The one-way repeated measures run of Origin (8 subjects, 4 levels) as indexed rows `level,y,subject`.
fn rm_one_way_csv() -> String {
    let table = [
        [22.5244, 23.5244, 24.5244, 25.5244],
        [18.138, 19.677, 22.5219, 24.6265],
        [17.0564, 21.0059, 19.8137, 22.3672],
        [23.5919, 22.9043, 26.4075, 24.4996],
        [19.4001, 19.1614, 18.8032, 21.3784],
        [20.3396, 22.2064, 23.9391, 25.4933],
        [21.2722, 21.8676, 23.4055, 25.5475],
        [15.6833, 19.3813, 19.8708, 19.163],
    ];
    let mut text = String::from("level,y,subject\n");
    for (s, row) in table.iter().enumerate() {
        for (l, v) in row.iter().enumerate() {
            text.push_str(&format!("L{},{v},S{}\n", l + 1, s + 1));
        }
    }
    text
}

#[test]
fn rmanova_reports_origins_one_way_tables_and_refuses_what_it_cannot_do() {
    let dir = scratch("rmanova1");
    let file = dir.join("rm1.csv");
    std::fs::write(&file, rm_one_way_csv()).unwrap();
    let file = file.to_str().unwrap();
    let export = dir.join("rm1-out.csv");
    let (ok, out, err) =
        argos(&["analyze", "rmanova", file, "--y", "level,y,subject", "--export", export.to_str().unwrap()]);
    assert!(ok, "{err}");
    assert!(out.contains("One-way repeated measures ANOVA") && out.contains("ANOVAOneWayRM1"), "{out}");
    assert!(out.contains("15.672") && out.contains("Intercept") && out.contains("804.75"), "{out}");
    assert!(out.contains("Tukey means comparison"), "{out}");
    let exported = std::fs::read_to_string(&export).unwrap();
    for text in ["Greenhouse-Geisser", "Huynh-Feldt", "Lower-bound", "0.94848", "0.963657", "9.86391", "3.54149"] {
        assert!(exported.contains(text), "{text} is missing from {exported}");
    }
    let (ok, out, err) = argos(&["analyze", "rmanova", file, "--y", "level,y,subject", "--comparison", "none"]);
    assert!(ok && !out.contains("means comparison"), "{out}{err}");

    // Dunnett against the second level; a control past the last level is refused.
    let (ok, out, err) =
        argos(&["analyze", "rmanova", file, "--y", "level,y,subject", "--comparison", "dunnett", "--control", "2"]);
    assert!(ok && out.contains("Dunnett: every other level against the control"), "{out}{err}");
    let (ok, _, err) =
        argos(&["analyze", "rmanova", file, "--y", "level,y,subject", "--comparison", "dunnett", "--control", "5"]);
    assert!(!ok && err.contains("control level"), "{err}");

    // Two columns are too few, and the interaction of a one-way design is refused.
    // A header line with nothing under it is imported as data; the refusal says so.
    let header = dir.join("header_only.csv");
    std::fs::write(&header, "level,y,subject\n").unwrap();
    let (ok, _, err) = argos(&["analyze", "rmanova", header.to_str().unwrap(), "--y", "level,y,subject"]);
    assert!(!ok && err.contains("only row holds that name as data") && err.contains("no data rows"), "{err}");
    let (ok, _, err) = argos(&["analyze", "rmanova", file, "--y", "level,nosuch,subject"]);
    assert!(!ok && err.contains("'nosuch' was not found") && !err.contains("only row"), "{err}");
    let (ok, _, err) = argos(&["analyze", "rmanova", file, "--y", "level,y"]);
    assert!(!ok && err.contains("FACTOR,DATA,SUBJECT"), "{err}");
    let (ok, _, err) = argos(&["analyze", "rmanova", file, "--y", "level,y,subject", "--interaction"]);
    assert!(!ok && err.contains("two-way"), "{err}");
    let (ok, _, err) = argos(&["analyze", "rmanova", file, "--y", "level,y,subject", "--x-range", "1:3"]);
    assert!(!ok, "{err}");
    // An option of the two-way design is named even when the columns are counted against the one-way one.
    let (ok, _, err) = argos(&["analyze", "rmanova", file, "--y", "a,level,y,subject", "--between", "a"]);
    assert!(!ok && err.contains("--between belongs to the two-way design"), "{err}");

    // Constant data: no infinite F for the intercept, and the reasons are given.
    let flat = dir.join("flat.csv");
    std::fs::write(&flat, "level,y,s\nL1,5,a\nL2,5,a\nL1,5,b\nL2,5,b\nL1,5,c\nL2,5,c\n").unwrap();
    let (ok, out, err) = argos(&["analyze", "rmanova", flat.to_str().unwrap(), "--y", "level,y,s"]);
    assert!(ok && !out.contains("inf"), "{out}{err}");
    assert!(out.contains("no variation between subjects") && out.contains("level: no F"), "{out}");
}

#[test]
fn rmanova_two_way_has_an_error_term_per_effect() {
    let dir = scratch("rmanova2");
    let file = dir.join("rm2.csv");
    // The 6 subjects of the Origin run, A (2 levels) by B (3 levels), one number per cell.
    let cells = [
        [32.6833, 33.3234, 31.7134, 35.1833, 34.4234, 33.5134],
        [34.0195, 34.1319, 33.1258, 34.1635, 36.0622, 36.4435],
        [30.368, 30.1007, 29.7489, 32.7849, 30.9238, 31.9115],
        [30.0507, 29.5896, 29.8773, 30.6486, 32.8153, 31.4332],
        [33.6047, 33.1549, 34.0038, 35.4702, 34.2338, 36.4597],
        [32.5875, 32.353, 33.6288, 34.7314, 35.5193, 33.6986],
    ];
    let mut text = String::from("a,b,y,s\n");
    for (s, row) in cells.iter().enumerate() {
        for (c, v) in row.iter().enumerate() {
            text.push_str(&format!("A{},B{},{v},S{}\n", c / 3 + 1, c % 3 + 1, s + 1));
        }
    }
    std::fs::write(&file, text).unwrap();
    let file = file.to_str().unwrap();
    let (ok, out, err) = argos(&["analyze", "rmanova", file, "--y", "a,b,y,s", "--two-way", "--interaction"]);
    assert!(ok, "{err}");
    assert!(out.contains("Two-way repeated measures ANOVA") && out.contains("ANOVATwoWayRM1"), "{out}");
    assert!(out.contains("Error(a*b)") && out.contains("2181.6") && out.contains("0.9115"), "{out}");
    // Without the interaction (Origin's default) there is no A*B row.
    let (ok, out, err) = argos(&["analyze", "rmanova", file, "--y", "a,b,y,s", "--two-way"]);
    assert!(ok && !out.contains("Error(a*b)"), "{out}{err}");
    // Comparisons of each factor and of the cells, and the multivariate tests.
    let export = dir.join("out.csv");
    let export_path = export.to_str().unwrap();
    let (ok, out, err) = argos(&[
        "analyze",
        "rmanova",
        file,
        "--y",
        "a,b,y,s",
        "--two-way",
        "--interaction",
        "--comparison",
        "bonferroni",
        "--export",
        export_path,
    ]);
    assert!(ok, "{err}");
    assert!(out.contains("Bonferroni means comparison, b within a"), "{out}");
    let sheet = std::fs::read_to_string(&export).unwrap();
    assert!(sheet.contains("Multivariate Tests") && sheet.contains("a*b (Roy's Largest Root)"), "{sheet}");
    // The descriptive statistics of the A*B cells: a row per cell with --cell-descriptive, which is the mean of the
    // first column of `cells` (A1 and B1) over the six subjects, not without it.
    let cells_export = dir.join("cells.csv");
    let (ok, _, err) = argos(&[
        "analyze",
        "rmanova",
        file,
        "--y",
        "a,b,y,s",
        "--two-way",
        "--interaction",
        "--cell-descriptive",
        "--export",
        cells_export.to_str().unwrap(),
    ]);
    assert!(ok, "{err}");
    let sheet = std::fs::read_to_string(&cells_export).unwrap();
    let want = cells.iter().map(|row| row[0]).sum::<f64>() / 6.0;
    let cell_row = sheet.lines().find(|l| l.contains("A1 / B1")).unwrap_or_else(|| panic!("{sheet}"));
    let listed = cell_row.split(',').filter_map(|f| f.trim().parse::<f64>().ok());
    assert!(listed.clone().any(|v| (v - want).abs() < 1e-4), "{cell_row} against {want}");
    let plain = dir.join("plain.csv");
    let (ok, _, err) = argos(&[
        "analyze",
        "rmanova",
        file,
        "--y",
        "a,b,y,s",
        "--two-way",
        "--interaction",
        "--export",
        plain.to_str().unwrap(),
    ]);
    assert!(ok, "{err}");
    assert!(!std::fs::read_to_string(&plain).unwrap().contains("A1 / B1"));
    let (ok, _, err) = argos(&["analyze", "rmanova", file, "--y", "a,b,y,s", "--two-way", "--cell-descriptive"]);
    assert!(!ok && err.contains("--cell-descriptive needs --two-way and --interaction"), "{err}");
    let (ok, _, err) = argos(&[
        "analyze",
        "rmanova",
        file,
        "--y",
        "a,b,y,s",
        "--two-way",
        "--interaction",
        "--cell-descriptive",
        "--no-descriptive",
    ]);
    assert!(!ok && err.contains("cannot be used with"), "{err}");
    // Dunnett's test of each factor against its control: --control for A and --control-b for B; the cells get none.
    let dunnett =
        ["analyze", "rmanova", file, "--y", "a,b,y,s", "--two-way", "--interaction", "--comparison", "dunnett"];
    let (ok, out, err) = argos(&[&dunnett[..], &["--control-b", "2"]].concat());
    assert!(ok, "{err}");
    assert!(out.contains("Dunnett: every other level of b against the control B2"), "{out}");
    assert!(out.contains("Dunnett compares the levels of each factor only"), "{out}");
    let (ok, _, err) = argos(&[&dunnett[..], &["--control-b", "4"]].concat());
    assert!(!ok && err.contains("factor B"), "{err}");
    let (ok, _, err) = argos(&["analyze", "rmanova", file, "--y", "a,b,y,s", "--control-b", "2"]);
    assert!(!ok && err.contains("--control-b belongs to the two-way design"), "{err}");
    // One factor not repeated: the mixed design. Each subject here has both levels of a, so it is refused.
    let (ok, _, err) = argos(&["analyze", "rmanova", file, "--y", "a,b,y,s", "--two-way", "--between", "a"]);
    assert!(!ok && err.contains("two levels of a"), "{err}");
    let mixed = dir.join("mixed.csv");
    let mut text = String::from("a,b,y,s\n");
    for (s, row) in cells.iter().enumerate() {
        for (c, v) in row.iter().take(3).enumerate() {
            text.push_str(&format!("G{},B{},{v},S{}\n", s / 3 + 1, c + 1, s + 1));
        }
    }
    std::fs::write(&mixed, text).unwrap();
    let mixed = mixed.to_str().unwrap();
    // A mixed design with both factors repeated: the refusal points to --between.
    for interaction in [&["--interaction"][..], &[]] {
        let (ok, _, err) =
            argos(&[&["analyze", "rmanova", mixed, "--y", "a,b,y,s", "--two-way"], interaction].concat());
        assert!(!ok && err.contains("only one level of a") && err.contains("--between a"), "{err}");
    }
    let run = ["analyze", "rmanova", mixed, "--y", "a,b,y,s", "--two-way", "--between", "a", "--interaction"];
    let (ok, out, err) = argos(&[&run[..], &["--comparison", "tukey", "--cell-comparison", "a-within-b"]].concat());
    assert!(ok, "{err}");
    assert!(out.contains("Two-way mixed-design ANOVA of 6 subjects") && out.contains("Error(b)"), "{out}");
    assert!(out.contains("Tukey means comparison, a within b") && !out.contains("comparison, b within a"), "{out}");
    let (ok, _, err) = argos(&[&run[..], &["--comparison", "dunnett"]].concat());
    assert!(!ok && err.contains("Dunnett") && err.contains("mixed design"), "{err}");
    let (ok, _, err) = argos(&["analyze", "rmanova", file, "--y", "a,b,y,s", "--two-way", "--cell-comparison", "both"]);
    assert!(!ok && err.contains("--interaction"), "{err}");
    let (ok, _, err) = argos(&["analyze", "rmanova", file, "--y", "a,y,s", "--two-way"]);
    assert!(!ok && err.contains("FACTOR_A,FACTOR_B,DATA,SUBJECT"), "{err}");
}

/// The rows of an exported sheet that are numbers (the header rows are not).
fn numeric_rows(text: &str) -> Vec<Vec<f64>> {
    text.lines().filter_map(|l| l.split(',').map(|v| v.parse::<f64>().ok()).collect::<Option<Vec<f64>>>()).collect()
}

/// 16 samples of a ramp (column "ramp", 0..15) and a short pair of Haar coefficient columns.
fn wavelet_file(dir: &Path) -> PathBuf {
    let s = std::f64::consts::SQRT_2;
    // x = 4 2 5 5 1 7 0 0: ca = (6 10 8 0) / sqrt2, cd = (2 0 -6 0) / sqrt2 (Haar, Origin's alignment).
    let (ca, cd) = ([6.0 / s, 10.0 / s, 8.0 / s, 0.0], [2.0 / s, 0.0, -6.0 / s, 0.0]);
    let mut text = String::from("t,ramp,ca,cd\n");
    for i in 0..16 {
        let (a, d) = if i < 4 { (ca[i].to_string(), cd[i].to_string()) } else { (String::new(), String::new()) };
        text.push_str(&format!("{i},{i},{a},{d}\n"));
    }
    let path = dir.join("wavelet.csv");
    std::fs::write(&path, text).unwrap();
    path
}

#[test]
fn wavelet_mdwt_writes_the_levels_coarsest_first() {
    // Haar, periodic, two levels of the ramp 0..15 (the file of the test below). By hand: ca1[k] = (4k+1)/sqrt2,
    // cd1[k] = -1/sqrt2, so ca2[k] = 8k+3 for k = 0..3 and cd2[k] = -2. The report order is CA2, CD2, CD1.
    let dir = scratch("mdwt");
    let data = wavelet_file(&dir);
    let out = dir.join("mdwt.csv");
    let (ok, stdout, stderr) = argos(&[
        "analyze",
        "wavelet-mdwt",
        data.to_str().unwrap(),
        "--y",
        "ramp",
        "--wavelet",
        "haar",
        "--level",
        "2",
        "--export",
        out.to_str().unwrap(),
    ]);
    assert!(ok, "stderr: {stderr}");
    assert!(stdout.contains("Multi-scale wavelet decomposition"), "{stdout}");
    let text = std::fs::read_to_string(&out).unwrap();
    let header = text.lines().nth(1).unwrap();
    assert!(
        header.contains("Approx Coeff of Haar mdwt on") && header.contains("Detail Coeff of Haar mdwt on"),
        "{text}"
    );
    let rows: Vec<Vec<f64>> = numeric_rows(&text);
    assert_eq!(rows.len(), 4, "{text}");
    let s = 2f64.sqrt();
    assert!((rows[0][0] - 3.0).abs() < 1e-12, "{rows:?}");
    assert!((rows[0][1] + 2.0).abs() < 1e-12, "{rows:?}");
    assert!((rows[0][2] + 1.0 / s).abs() < 1e-12, "{rows:?}");
    assert!((rows[3][0] - 27.0).abs() < 1e-12, "{rows:?}");
}

/// T803: Multi-Scale DWT refuses a level above the limit of the signal before computing, and names the limit.
#[test]
fn wavelet_mdwt_refuses_a_level_above_the_limit_of_the_signal() {
    // 16 points: periodic, the length halves evenly 4 times; zero-padded, until one point is left, also 4.
    let dir = scratch("mdwt-limit");
    let data = wavelet_file(&dir);
    for ext in ["periodic", "pad0"] {
        let (ok, _, stderr) =
            argos(&["analyze", "wavelet-mdwt", data.to_str().unwrap(), "--y", "ramp", "--level", "5", "--ext", ext]);
        assert!(!ok, "{ext}: a level of 5 is refused");
        assert!(stderr.contains("level 5 is too high: 16 points allow 4 levels"), "{ext}: {stderr}");
    }
    let (ok, _, stderr) = argos(&["analyze", "wavelet-mdwt", data.to_str().unwrap(), "--y", "ramp", "--level", "40"]);
    assert!(!ok && stderr.contains("allow 4 levels"), "{stderr}");
}

#[test]
fn wavelet_decompose_writes_the_coefficients_and_reconstruct_gives_them_back() {
    let dir = scratch("wavelet");
    let data = wavelet_file(&dir);
    let out = dir.join("dwt.csv");
    let (ok, stdout, stderr) = argos(&[
        "analyze",
        "wavelet-decompose",
        data.to_str().unwrap(),
        "--y",
        "ramp",
        "--wavelet",
        "haar",
        "--export",
        out.to_str().unwrap(),
    ]);
    assert!(ok, "stderr: {stderr}");
    assert!(stdout.contains("Wavelet decomposition"), "{stdout}");
    let text = std::fs::read_to_string(&out).unwrap();
    let rows: Vec<Vec<f64>> = numeric_rows(&text);
    assert_eq!(rows.len(), 8);
    // Ramp 0, 1, 2, ..: ca[k] = (x[2k] + x[2k+1]) / sqrt2, cd[k] = (x[2k] - x[2k+1]) / sqrt2 = -1 / sqrt2.
    assert!((rows[0][0] - 1.0 / 2f64.sqrt()).abs() < 1e-12 && (rows[0][1] + 1.0 / 2f64.sqrt()).abs() < 1e-12);
    assert!(text.lines().nth(1).unwrap().contains("Approx Coeff of Haar dwt on"), "{text}");

    let out = dir.join("idwt.csv");
    let (ok, _, stderr) = argos(&[
        "analyze",
        "wavelet-reconstruct",
        data.to_str().unwrap(),
        "--y",
        "ca",
        "--with",
        "cd",
        "--export",
        out.to_str().unwrap(),
    ]);
    assert!(ok, "stderr: {stderr}");
    let got: Vec<f64> = numeric_rows(&std::fs::read_to_string(&out).unwrap()).into_iter().map(|r| r[0]).collect();
    let want = [4.0, 2.0, 5.0, 5.0, 1.0, 7.0, 0.0, 0.0];
    assert_eq!(got.len(), 8);
    for (g, w) in got.iter().zip(want) {
        assert!((g - w).abs() < 1e-12, "{got:?}");
    }
}

#[test]
fn wavelet_denoise_and_smooth_run_and_refuse_what_origin_refuses() {
    let dir = scratch("wavelet-denoise");
    let data = wavelet_file(&dir);
    let out = dir.join("den.csv");
    let (ok, _, stderr) = argos(&[
        "analyze",
        "wavelet-denoise",
        data.to_str().unwrap(),
        "--y",
        "ramp",
        "--wavelet",
        "db2",
        "--level",
        "2",
        "--percent",
        "0",
        "--export",
        out.to_str().unwrap(),
    ]);
    assert!(ok, "stderr: {stderr}");
    // A threshold of 0 % keeps every coefficient: the ramp comes back.
    let rows = numeric_rows(&std::fs::read_to_string(&out).unwrap());
    assert_eq!(rows.len(), 16);
    for (i, r) in rows.iter().enumerate() {
        assert!((r[1] - i as f64).abs() < 1e-9, "row {i}: {r:?}");
    }
    // Four levels do not fit 16 periodic points (limit 3), as in Origin.
    let (ok, _, stderr) = argos(&["analyze", "wavelet-denoise", data.to_str().unwrap(), "--y", "ramp", "--level", "4"]);
    assert!(!ok && stderr.contains("level 4"), "{stderr}");
    let (ok, _, stderr) =
        argos(&["analyze", "wavelet-smooth", data.to_str().unwrap(), "--y", "ramp", "--wavelet", "x"]);
    assert!(!ok && stderr.contains("not a wavelet"), "{stderr}");
    let (ok, stdout, stderr) = argos(&[
        "analyze",
        "wavelet-smooth",
        data.to_str().unwrap(),
        "--y",
        "ramp",
        "--wavelet",
        "db2",
        "--cutoff",
        "50",
    ]);
    assert!(ok, "stderr: {stderr}");
    assert!(stdout.contains("Wavelet smoothing"), "{stdout}");
}

#[test]
fn cwt_writes_one_column_per_scale_and_refuses_what_origin_refuses() {
    let dir = scratch("cwt");
    // A unit impulse at row 8 of 16, and the scales 1, 2.9, 4.
    let mut text = String::from(
        "t,sig,scale
",
    );
    for i in 0..16 {
        let s = ["1", "2.9", "4"].get(i).copied().unwrap_or("");
        text.push_str(&format!(
            "{i},{},{s}
",
            if i == 8 { 1 } else { 0 }
        ));
    }
    let data = dir.join("cwt.csv");
    std::fs::write(&data, text).unwrap();
    let out = dir.join("cwt-out.csv");
    let (ok, stdout, stderr) = argos(&[
        "analyze",
        "cwt",
        data.to_str().unwrap(),
        "--y",
        "sig",
        "--with",
        "scale",
        "--wavelet",
        "mexhat",
        "--export",
        out.to_str().unwrap(),
    ]);
    assert!(ok, "stderr: {stderr}");
    assert!(stdout.contains("Continuous wavelet") && stdout.contains("CWTResults1"), "{stdout}");
    let text = std::fs::read_to_string(&out).unwrap();
    let rows = numeric_rows(&text);
    assert_eq!(rows.len(), 16);
    assert_eq!(rows[0].len(), 3);
    // Scale 2.9 is cut to 2, so its column differs from scale 4 and both are centred half a sample after the impulse.
    assert!((rows[8][1] - rows[9][1]).abs() < 1e-12 && (rows[7][1] - rows[10][1]).abs() < 1e-12, "{rows:?}");
    assert!(text.contains("cwt of B, C"), "{text}");
    let (ok, _, stderr) =
        argos(&["analyze", "cwt", data.to_str().unwrap(), "--y", "sig", "--with", "scale", "--param", "3"]);
    assert!(!ok && stderr.contains("wave number"), "{stderr}");
}

/// T803: `--pseudo-frequency` and `--coefficient-matrix` make what the window makes: the Pseudo-Frequency column beside the
/// scales, a matrix book with one row per scale, and a heat map. Without them the output does not change.
#[test]
fn cwt_pseudo_frequency_and_coefficient_matrix_write_their_outputs() {
    let dir = scratch("cwt-outputs");
    // The impulse and the scales of the test above: scales 1, 2.9 and 4 in rows 0 to 2, X = 0 to 15 with step 1.
    let mut text = String::from("t,sig,scale\n");
    for i in 0..16 {
        let s = ["1", "2.9", "4"].get(i).copied().unwrap_or("");
        text.push_str(&format!("{i},{},{s}\n", if i == 8 { 1 } else { 0 }));
    }
    let data = dir.join("cwt.csv");
    std::fs::write(&data, text).unwrap();
    let file = data.to_str().unwrap();
    let plain_csv = dir.join("plain.csv");
    let (ok, _, stderr) =
        argos(&["analyze", "cwt", file, "--y", "sig", "--with", "scale", "--export", plain_csv.to_str().unwrap()]);
    assert!(ok, "stderr: {stderr}");
    let plain_project = dir.join("plain.argos");
    let (ok, _, stderr) =
        argos(&["analyze", "cwt", file, "--y", "sig", "--with", "scale", "--save", plain_project.to_str().unwrap()]);
    assert!(ok, "stderr: {stderr}");
    let p = argos_io::project_file::load(&plain_project).unwrap();
    assert!(p.matrix_books().next().is_none(), "no matrix without the option");
    assert!(
        p.workbooks()
            .flat_map(|b| b.sheets.iter())
            .flat_map(|s| s.columns.iter())
            .all(|c| c.long_name != "Pseudo-Frequency")
    );

    let with_csv = dir.join("with.csv");
    let project = dir.join("cwt.argos");
    let (ok, stdout, stderr) = argos(&[
        "analyze",
        "cwt",
        file,
        "--y",
        "sig",
        "--with",
        "scale",
        "--pseudo-frequency",
        "--coefficient-matrix",
        "--export",
        with_csv.to_str().unwrap(),
        "--save",
        project.to_str().unwrap(),
    ]);
    assert!(ok, "stderr: {stderr}");
    assert!(stdout.contains("CWTResults1") && stdout.contains("graph"), "{stdout}");
    // The results sheet is the same as without the options.
    assert_eq!(std::fs::read_to_string(&with_csv).unwrap(), std::fs::read_to_string(&plain_csv).unwrap());

    let p = argos_io::project_file::load(&project).unwrap();
    let book = p.workbooks().next().unwrap();
    // Pseudo-Frequency = Fc / (floor(s) * dt) with Fc = 0.8125 for the Morlet wave number 5 (19.9) and dt = 1: the
    // scales 1, 2.9 and 4 cut to 1, 2 and 4. Missing below the last scale.
    let (pseudo_id, pseudo) = book
        .sheets
        .iter()
        .flat_map(|s| s.columns.iter())
        .find(|c| c.long_name == "Pseudo-Frequency")
        .map(|c| (c.id, c.numeric().unwrap().to_vec()))
        .expect("a Pseudo-Frequency column");
    let fc = 0.8125;
    assert_eq!(pseudo.len(), 16);
    for (k, floor) in [1.0, 2.0, 4.0].into_iter().enumerate() {
        assert!((pseudo[k] - fc / floor).abs() < 1e-12, "row {k}: {}", pseudo[k]);
    }
    assert!(pseudo[3..].iter().all(|v| v.is_nan()), "{pseudo:?}");

    // The matrix: one row per scale (the scales are not evenly spaced, so the rows stand at 1 to 3), 16 columns over X.
    let m = &p.matrix_books().next().expect("a coefficient matrix book").sheets[0];
    assert_eq!((m.rows, m.cols), (3, 16));
    assert_eq!((m.x_from, m.x_to), (0.0, 15.0));
    assert_eq!((m.y_from, m.y_to), (1.0, 3.0));
    let results = book.sheets.iter().find(|s| s.name == "CWTResults1").expect("the results sheet");
    for (k, result) in results.columns.iter().take(3).enumerate() {
        for (j, want) in result.numeric().unwrap().iter().enumerate() {
            assert!((m.value(k, j) - want).abs() < 1e-12, "row {k} column {j}: {} vs {want}", m.value(k, j));
        }
    }
    // The heat map labels its Y ticks with the Pseudo-Frequency column.
    let labelled = p.graphs().any(|g| {
        g.layers.first().is_some_and(|l| {
            matches!(l.y_axis.tick_label_source, argos_core::graph::TickLabelSource::Column { column } if column == pseudo_id)
        })
    });
    assert!(labelled, "a heat map whose Y tick labels are the pseudo-frequencies");
}

/// Origin's Peak Analyzer goal Subtract Baseline: User Defined anchors by the 2nd derivative,
/// Subtracted_Data Y1 and Baseline_Data Y1 beside the curve.
#[test]
fn baseline_goal_subtract_writes_origins_columns() {
    let dir = scratch("baseline-goal");
    let mut text = String::from("x,y\n");
    for k in 0..401 {
        let x = k as f64 * 0.05;
        let g = |c: f64, w: f64| (-(x - c) * (x - c) / w).exp();
        text.push_str(&format!("{x},{}\n", 0.2 + 0.01 * x + g(5.0, 0.5) + 0.6 * g(12.0, 0.8)));
    }
    let data = dir.join("two.csv");
    std::fs::write(&data, text).unwrap();
    let out = dir.join("out.csv");
    let (ok, stdout, stderr) = argos(&[
        "analyze",
        "peaks",
        data.to_str().unwrap(),
        "--baseline-goal",
        "subtract",
        "--export",
        out.to_str().unwrap(),
    ]);
    assert!(ok, "stderr: {stderr}");
    assert!(stdout.contains("through 8 anchor points"), "{stdout}");
    let csv = std::fs::read_to_string(&out).unwrap();
    let header = csv.lines().next().unwrap();
    assert!(header.contains("Subtracted_Data Y1") && header.contains("Baseline_Data Y1"), "{header}");
    let (ok, _, stderr) =
        argos(&["analyze", "peaks", data.to_str().unwrap(), "--baseline-goal", "create", "--integrate"]);
    assert!(!ok && stderr.contains("only makes the baseline"), "{stderr}");
}

/// T296: the charge of each sweep of a cyclic voltammogram.
#[test]
fn cv_charge_splits_the_sweeps() {
    let dir = scratch("cv-charge");
    let data = dir.join("cv.csv");
    std::fs::write(
        &data,
        "E,I
0,2
0.25,2
0.5,2
0.75,2
1,2
0.75,-1
0.5,-1
0.25,-1
0,-1
",
    )
    .unwrap();
    let d = data.to_str().unwrap();
    let (ok, stdout, stderr) = argos(&["analyze", "cv-charge", d, "--y", "I", "--scan-rate", "0.1"]);
    assert!(ok, "stderr: {stderr}");
    assert!(stdout.contains("anodic") && stdout.contains("cathodic"), "{stdout}");
    assert!(stdout.contains("20"), "2 A over 1 V at 0.1 V/s: {stdout}");
    let (ok, _, stderr) = argos(&["analyze", "cv-charge", d, "--y", "I", "--scan-rate", "0"]);
    assert!(!ok && stderr.contains("scan rate"), "{stderr}");
}

/// `--baseline als` (T318): the Asymmetric Least Squares baseline stays on the sloping background.
#[test]
fn als_baseline_goal_follows_the_background() {
    let dir = scratch("baseline-als");
    let mut text = String::from("x,y\n");
    for k in 0..401 {
        let x = k as f64 * 0.05;
        text.push_str(&format!("{x},{}\n", 0.2 + 0.01 * x + (-(x - 10.0) * (x - 10.0) / 0.5).exp()));
    }
    let data = dir.join("one.csv");
    std::fs::write(&data, text).unwrap();
    let out = dir.join("out.csv");
    let (ok, _, stderr) = argos(&[
        "analyze",
        "peaks",
        data.to_str().unwrap(),
        "--baseline-goal",
        "create",
        "--baseline",
        "als",
        "--als-smoothing",
        "6",
        "--export",
        out.to_str().unwrap(),
    ]);
    assert!(ok, "stderr: {stderr}");
    let csv = std::fs::read_to_string(&out).unwrap();
    let rows = numeric_rows(&csv);
    // Row 200 is x = 10, the top of the peak: the baseline stays near 0.3.
    assert!((rows[200][2] - 0.3).abs() < 0.02, "{:?}", rows[200]);
    let (ok, _, stderr) =
        argos(&["analyze", "peaks", data.to_str().unwrap(), "--baseline", "als", "--als-asymmetric", "2"]);
    assert!(!ok && stderr.contains("asymmetric factor"), "{stderr}");
}

/// The XPS baselines, Straight Line and Min&Max of the Peak Analyzer (T781).
#[test]
fn xps_line_and_min_max_baselines_run_from_the_command_line() {
    let dir = scratch("baseline-xps");
    // A peak on its own Shirley background (0.3 of its running area) over 2, written from high to low X.
    let (mut rows, mut below, mut last) = (Vec::new(), 0.0, 0.0);
    for k in 0..401 {
        let x = 280.0 + f64::from(k) * 0.05;
        let peak = 10.0 * (-(x - 288.0) * (x - 288.0) / 0.5).exp();
        below += 0.3 * 0.025 * (peak + last);
        last = peak;
        rows.push((x, peak, below));
    }
    let mut text = String::from("x,y\n");
    for (x, peak, below) in rows.iter().rev() {
        text.push_str(&format!("{x},{}\n", 2.0 + peak + below));
    }
    let data = dir.join("xps.csv");
    std::fs::write(&data, text).unwrap();
    let (path, out) = (data.to_str().unwrap(), dir.join("out.csv"));
    let run = |more: &[&str]| {
        let _ = std::fs::remove_file(&out);
        let mut args = vec!["analyze", "peaks", path, "--export", out.to_str().unwrap()];
        args.extend(more);
        let (ok, stdout, stderr) = argos(&args);
        let columns = std::fs::read_to_string(&out).map(|t| numeric_rows(&t)).unwrap_or_default();
        (ok, stdout, stderr, columns)
    };
    // Create Baseline: from 0 at the low X end, as Origin writes it; snapped it lies under the data.
    for (snap, add) in [("false", 0.0), ("true", 2.0)] {
        let goal = ["--baseline-goal", "create", "--baseline", "shirley", "--xps-snap", snap];
        let (ok, stdout, stderr, t) = run(&goal);
        assert!(ok, "{stderr}");
        assert!(stdout.contains("Shirley, k = 0.3, ") && stdout.contains("Final Height 2 at X = 280"), "{stdout}");
        for (row, (_, _, below)) in t.iter().zip(rows.iter().rev()) {
            assert!((row[2] - (below + add)).abs() < 1e-6, "{row:?} {below}");
        }
    }
    // The peak goals subtract the snapped baseline: the peak has its own height and area.
    let (ok, stdout, stderr, _) = run(&["--baseline", "shirley", "--integrate", "--direction", "positive"]);
    // (Between Origin's markers, which leave out the last 0.05 % of the tails.)
    assert!(ok && stdout.contains("12.527"), "10 sqrt(pi / 2) = 12.533: {stdout} {stderr}");
    let (ok, stdout, stderr, _) = run(&["--baseline", "tougaard", "--baseline-goal", "subtract"]);
    assert!(ok && stdout.contains("Tougaard, k = "), "{stdout} {stderr}");
    let given = ["--baseline", "tougaard", "--baseline-goal", "create", "--tougaard-parameter", "2866"];
    let (ok, stdout, stderr, _) = run(&[&given[..], &["--xps-energies", ":282"]].concat());
    assert!(ok && stdout.contains("k = 2866") && stdout.contains("at X = 282"), "{stdout} {stderr}");
    // A typed line, and Min&Max.
    let line = ["--baseline", "straight-line", "--intercept", "-1", "--slope", "0.5", "--baseline-goal", "create"];
    let (ok, stdout, stderr, t) = run(&line);
    assert!(ok && stdout.contains("A (Intercept) = -1, B (Slope) = 0.5"), "{stdout} {stderr}");
    assert!(t.iter().all(|r| (r[2] - (0.5 * r[0] - 1.0)).abs() < 1e-6), "{:?}", t[0]);
    let (ok, stdout, stderr, _) = run(&["--baseline", "min-max", "--count", "1"]);
    assert!(ok, "{stdout} {stderr}");
    // Integrated from the minimum of the data, 2 at the low X end.
    let (ok, stdout, stderr, _) =
        run(&["--baseline", "min-max", "--integrate", "--count", "1", "--direction", "positive"]);
    let (_, constant, _, _) = run(&["--baseline", "minimum", "--integrate", "--count", "1", "--direction", "positive"]);
    assert!(ok && stdout.contains("Peak 1 of B") && stdout == constant, "{stdout} {stderr} {constant}");
    // Refusals name the option.
    for (args, why) in [
        (&["--baseline", "als", "--final-height", "2"][..], "--baseline shirley"),
        (&["--baseline", "shirley", "--tougaard-parameter", "2"], "needs --baseline tougaard"),
        (&["--baseline", "shirley", "--xps-rows", "a:3"], "--xps-rows"),
        (&["--baseline", "shirley", "--xps-rows", "400:"], "three points"),
        (&["--baseline", "end-points", "--slope", "2"], "--baseline straight-line"),
        (&["--baseline", "min-max", "--fit", "gauss"], "Min&Max"),
    ] {
        let (ok, _, stderr, _) = run(args);
        assert!(!ok && stderr.contains(why), "{args:?}: {stderr}");
    }
}

/// `analyze fsd` (T341): Fourier self-deconvolution writes the narrowed curve beside the input.
#[test]
fn fsd_narrows_the_bands() {
    let dir = scratch("fsd");
    let mut text = String::from("x,y\n");
    for k in 0..512 {
        let x = k as f64 * 0.05;
        let l = |c: f64| 1.0 / ((x - c) * (x - c) + 1.0);
        text.push_str(&format!("{x},{}\n", l(12.3) + l(13.3)));
    }
    let data = dir.join("two.csv");
    std::fs::write(&data, text).unwrap();
    let out = dir.join("out.csv");
    let (ok, _, stderr) = argos(&[
        "analyze",
        "fsd",
        data.to_str().unwrap(),
        "--fwhm",
        "2",
        "--k",
        "3",
        "--export",
        out.to_str().unwrap(),
    ]);
    assert!(ok, "stderr: {stderr}");
    let csv = std::fs::read_to_string(&out).unwrap();
    assert!(csv.lines().next().unwrap().contains("FSD of"), "{csv:.200}");
    let rows = numeric_rows(&csv);
    let v: Vec<f64> = rows.iter().map(|r| r[2]).collect();
    let tops = (1..v.len() - 1).filter(|&i| v[i] > v[i - 1] && v[i] >= v[i + 1] && v[i] > 0.5).count();
    assert_eq!(tops, 2, "two bands after FSD");
    let (ok, _, stderr) = argos(&["analyze", "fsd", data.to_str().unwrap(), "--fwhm", "2", "--k", "1"]);
    assert!(!ok && stderr.contains("enhancement factor"), "{stderr}");
}

/// `analyze peaks --fsd-fwhm` (T344): the search on the FSD-narrowed curve finds two hidden bands.
#[test]
fn the_fsd_peak_search_finds_hidden_bands() {
    let dir = scratch("fsd-peaks");
    let mut text = String::from("x,y\n");
    for k in 0..512 {
        let x = k as f64 * 0.05;
        let l = |c: f64| 1.0 / ((x - c) * (x - c) + 1.0);
        text.push_str(&format!("{x},{}\n", 0.1 + l(12.3) + l(13.3)));
    }
    let data = dir.join("two.csv");
    std::fs::write(&data, text).unwrap();
    let (ok, stdout, stderr) =
        argos(&["analyze", "peaks", data.to_str().unwrap(), "--integrate", "--baseline", "minimum"]);
    assert!(ok, "stderr: {stderr}");
    assert!(stdout.contains("Peak 1") && !stdout.contains("Peak 2"), "{stdout}");
    let (ok, stdout, stderr) = argos(&[
        "analyze",
        "peaks",
        data.to_str().unwrap(),
        "--integrate",
        "--baseline",
        "minimum",
        "--fsd-fwhm",
        "2",
        "--fsd-k",
        "3",
    ]);
    assert!(ok, "stderr: {stderr}");
    assert!(stdout.contains("Peak 2"), "{stdout}");
}

/// `analyze peaks --regions` (T352): piecewise peak fitting, one analysis per region.
#[test]
fn piecewise_regions_are_analysed_on_their_own() {
    let dir = scratch("piecewise");
    let mut text = String::from("x,y\n");
    for k in 0..401 {
        let x = k as f64 * 0.05;
        let g = |c: f64| (-(x - c) * (x - c) / 0.5).exp();
        let y = if x < 10.0 { 0.2 + g(5.0) } else { 1.0 + 0.5 * g(15.0) };
        text.push_str(&format!("{x},{y}\n"));
    }
    let data = dir.join("steps.csv");
    std::fs::write(&data, text).unwrap();
    let (ok, stdout, stderr) = argos(&[
        "analyze",
        "peaks",
        data.to_str().unwrap(),
        "--integrate",
        "--baseline",
        "minimum",
        "--regions",
        "0:9.95,10:20",
    ]);
    assert!(ok, "stderr: {stderr}");
    assert!(stdout.contains("region 1") && stdout.contains("region 2"), "{stdout}");
    let (ok, _, stderr) = argos(&["analyze", "peaks", data.to_str().unwrap(), "--regions", "0-9"]);
    assert!(!ok && stderr.contains("region"), "{stderr}");
}

#[test]
fn stats_percentiles_add_one_column_each() {
    let dir = scratch("stats-percentiles");
    let data = groups_file(&dir);
    let file = data.to_str().unwrap();
    let (ok, out, err) = argos(&["analyze", "stats", file, "--y", "untreated", "--percentiles", "5,97.5"]);
    assert!(ok, "{err}");
    assert!(out.contains("P5") && out.contains("P97.5"), "{out}");
    let (ok, _, err) = argos(&["analyze", "stats", file, "--y", "untreated", "--percentiles", "101"]);
    assert!(!ok && err.contains("between 0 and 100"), "{err}");
}

#[test]
fn stats_and_rowstats_take_every_quantity_weights_and_a_divisor() {
    // T763.
    let dir = scratch("stats-weights");
    let path = dir.join("weights.csv");
    std::fs::write(&path, "a,b,w,e\n1,10,1,1\n2,20,1,2\n4,40,2,0\n").unwrap();
    let file = path.to_str().unwrap();
    let export = dir.join("out.csv");
    let table = |extra: &[&str]| -> Vec<(String, String)> {
        let mut args = vec!["analyze", "stats", file, "--export", export.to_str().unwrap()];
        args.extend_from_slice(extra);
        let (ok, _, err) = argos(&args);
        assert!(ok, "{args:?}: {err}");
        let text = std::fs::read_to_string(&export).unwrap();
        let (first, last) = (text.lines().next().unwrap(), text.lines().last().unwrap());
        first.split(',').map(str::to_string).zip(last.split(',').map(str::to_string)).collect()
    };
    let value = |t: &[(String, String)], name: &str| -> f64 {
        t.iter().find(|c| c.0 == name).unwrap_or_else(|| panic!("{name}: {t:?}")).1.parse().unwrap()
    };
    let t = table(&["--y", "a", "--add", "every", "--weights", "w", "--divisor", "ws"]);
    assert_eq!((value(&t, "Mean"), value(&t, "Sum of Weights"), value(&t, "Index of Maximum")), (2.75, 4.0, 3.0));
    assert!((value(&t, "Variance") - 6.75 / 4.0).abs() < 1e-14);
    let t = table(&["--y", "a", "--add", "css,geomean", "--weight-method", "statistical"]);
    assert!((value(&t, "Mean") - 3.0 / 1.75).abs() < 1e-14 && (value(&t, "Geometric Mean") - 2.0).abs() < 1e-14);
    for (extra, part) in [
        (&["--weights", "e", "--weight-method", "instrumental"][..], "row 3: an error of 0"),
        (&["--weight-method", "instrumental"][..], "needs the columns with the errors"),
        (&["--weights", "w", "--weight-method", "statistical"][..], "leave the weight columns out"),
        (&["--weights", "w,e,w"][..], "3 weight column(s) for 2 data column(s)"),
    ] {
        let mut args = vec!["analyze", "stats", file, "--y", "a,b"];
        args.extend_from_slice(extra);
        let (ok, _, err) = argos(&args);
        assert!(!ok && err.contains(part), "{part}: {err}");
    }
    let (ok, out, err) = argos(&["analyze", "rowstats", file, "--y", "a,b,w", "--add", "range,indexmax,missing"]);
    assert!(ok, "{err}");
    assert!(out.contains("Range") && out.contains("Index of Maximum"), "{out}");
    let (ok, _, err) = argos(&["analyze", "rowstats", file, "--y", "a,b", "--add", "sumweights"]);
    assert!(!ok && err.contains("unknown quantity") && !err.contains("sumweights, "), "{err}");
}

#[test]
fn stats_groups_extremes_and_the_quantile_rule_from_the_command_line() {
    // T839. The group values follow the brief: group a holds 5, 6, 4, 8 and group b 7.5, 9, 11 and 3 (one empty group
    // cell and one missing value are left out). Quartiles with the right rule: a has Q1 (n + 1) / 4 = 1.25, so
    // 0.75 * 4 + 0.25 * 5 = 4.25.
    let dir = scratch("stats-groups");
    let path = dir.join("groups.csv");
    std::fs::write(&path, "g,val\na,5\nb,7.5\na,6\nb,9\na,4\nb,11\na,8\nb,\n,10\nb,3\n").unwrap();
    let file = path.to_str().unwrap();
    let (ok, out, err) = argos(&["analyze", "stats", file, "--y", "B", "--group", "g", "--add", "indexmin,indexmax"]);
    assert!(ok, "{err}");
    assert!(out.contains("Index of Minimum") && out.contains("Index of Maximum"), "{out}");
    let export = dir.join("out.csv");
    let (ok, _, err) = argos(&[
        "analyze",
        "stats",
        file,
        "--y",
        "B",
        "--group",
        "g",
        "--quantile-method",
        "right",
        "--export",
        export.to_str().unwrap(),
    ]);
    assert!(ok, "{err}");
    let text = std::fs::read_to_string(&export).unwrap();
    let header: Vec<&str> = text.lines().next().unwrap().split(',').collect();
    let q1 = header.iter().position(|h| *h == "Q1").unwrap_or_else(|| panic!("no Q1 in {text}"));
    let first: Vec<&str> = text.lines().nth(1).unwrap().split(',').collect();
    assert_eq!(first[q1].parse::<f64>().unwrap(), 4.25, "{text}");
    let (ok, out, err) = argos(&["analyze", "stats", file, "--y", "B", "--extremes"]);
    assert!(ok, "{err}");
    assert!(out.contains("ExtremeValues"), "{out}");
    // A data column cannot be a group, and the rule names are checked by the parser.
    let (ok, _, err) = argos(&["analyze", "stats", file, "--y", "B", "--group", "B"]);
    assert!(!ok && err.contains("is a data column and a group column"), "{err}");
    let (ok, _, err) = argos(&["analyze", "stats", file, "--y", "B", "--quantile-method", "median"]);
    assert!(!ok && err.contains("median"), "{err}");
}

#[test]
fn rowstats_limits_and_percentiles_from_the_command_line() {
    // T839: the brief's rows, 2, 4, 9, 5 with limits 0.315565877 and 9.684434123 (scipy.stats.t).
    let dir = scratch("rowstats-limits");
    let path = dir.join("rows.csv");
    std::fs::write(&path, "a,b,c,d\n2,4,9,5\n10,11,,15\n7,,,\n").unwrap();
    let file = path.to_str().unwrap();
    let (ok, out, err) = argos(&[
        "analyze",
        "rowstats",
        file,
        "--y",
        "a,b,c,d",
        "--add",
        "limits",
        "--percentiles",
        "10,90",
        "--quantile-method",
        "nearest",
    ]);
    assert!(ok, "{err}");
    assert!(out.contains("Lower 95% CL of Mean") && out.contains("Upper 95% CL of Mean"), "{out}");
    assert!(out.contains("P10") && out.contains("P90"), "{out}");
    let (ok, _, err) = argos(&["analyze", "rowstats", file, "--y", "a,b", "--add", "limits", "--level", "1.5"]);
    assert!(!ok && err.contains("between 0 and 1"), "{err}");
    let (ok, _, err) = argos(&["analyze", "rowstats", file, "--y", "a,b", "--percentiles", "101"]);
    assert!(!ok && err.contains("between 0 and 100"), "{err}");
}

#[test]
fn rowstats_quantile_rule_and_level_give_the_numbers_from_the_command_line() {
    // T839: row 1 holds 2, 4, 9, 5. scipy.stats.t at 90 %: limits 1.535942818711729 and 8.464057181288272; the right
    // rule gives P10 = 2 (position 0.5, the first value) and the IQR 5.5 (Q1 2.5, Q3 8).
    let dir = scratch("rowstats-rule");
    let path = dir.join("rows.csv");
    std::fs::write(&path, "a,b,c,d\n2,4,9,5\n10,11,,15\n7,,,\n").unwrap();
    let file = path.to_str().unwrap();
    let export = dir.join("out.csv");
    let (ok, _, err) = argos(&[
        "analyze",
        "rowstats",
        file,
        "--y",
        "a,b,c,d",
        "--add",
        "limits,iqr",
        "--level",
        "0.9",
        "--percentiles",
        "10",
        "--quantile-method",
        "right",
        "--export",
        export.to_str().unwrap(),
    ]);
    assert!(ok, "{err}");
    let text = std::fs::read_to_string(&export).unwrap();
    let header: Vec<&str> = text.lines().next().unwrap().split(',').collect();
    // The second line says the unit of each column ("across 2 columns"); the numbers of row 1 come third.
    let first: Vec<&str> = text.lines().nth(2).unwrap().split(',').collect();
    let value = |name: &str| {
        let i = header.iter().position(|h| *h == name).unwrap_or_else(|| panic!("no {name} in {text}"));
        first[i].parse::<f64>().unwrap()
    };
    assert!((value("Lower 90% CL of Mean") - 1.535942818711729).abs() < 1e-9, "{text}");
    assert!((value("Upper 90% CL of Mean") - 8.464057181288272).abs() < 1e-9, "{text}");
    assert_eq!(value("P10"), 2.0, "{text}");
    assert_eq!(value("IQR"), 5.5, "{text}");
}

#[test]
fn stats_combined_from_the_command_line_pools_the_columns() {
    // T839: a holds 1, 2, 4 and b holds 3, 5, 6: one row of six numbers, mean 21 / 6 = 3.5.
    let dir = scratch("stats-combined");
    let path = dir.join("two.csv");
    std::fs::write(&path, "a,b\n1,3\n2,5\n4,6\n").unwrap();
    let file = path.to_str().unwrap();
    let export = dir.join("out.csv");
    let (ok, _, err) =
        argos(&["analyze", "stats", file, "--y", "a,b", "--combined", "--export", export.to_str().unwrap()]);
    assert!(ok, "{err}");
    let text = std::fs::read_to_string(&export).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 2, "one row for the combined set: {text}");
    let header: Vec<&str> = lines[0].split(',').collect();
    // The label "A, B" is quoted, so the numbers start after its closing quote.
    let row: Vec<&str> = lines[1].split_once("\",").unwrap().1.split(',').collect();
    let value = |name: &str| row[header.iter().position(|h| *h == name).unwrap() - 1].parse::<f64>().unwrap();
    assert_eq!((value("N"), value("Mean")), (6.0, 3.5), "{text}");
}

#[test]
fn acceptance_sampling_designs_and_evaluates_plans_without_a_data_file() {
    // scipy (tools/acceptance-ref.py): AQL 1 %, LTPD 5 %, risks 5 % and 10 % give n 132, c 3.
    let (ok, out, err) = argos(&["analyze", "acceptance", "--aql", "0.01", "--ltpd", "0.05"]);
    assert!(ok, "{err}");
    assert!(out.contains("Sample size n") && out.contains("132"), "{out}");
    let dir = scratch("acceptance");
    let csv = dir.join("oc.csv");
    let (ok, out, err) =
        argos(&["analyze", "acceptance", "--n", "50", "--c", "1", "--lot", "1000", "--export", csv.to_str().unwrap()]);
    assert!(ok, "{err}");
    assert!(out.contains("AOQL") && out.contains("0.0158626"), "{out}");
    assert!(std::fs::read_to_string(&csv).unwrap().lines().count() > 100);
    let (ok, _, err) = argos(&["analyze", "acceptance", "--aql", "0.1", "--ltpd", "0.05"]);
    assert!(!ok && err.contains("below LTPD"), "{err}");
}

#[test]
fn acceptance_sampling_exact_for_a_finite_lot_needs_the_lot() {
    // T369: --exact with --lot gives the hypergeometric P(accept) (0.27169 at 50 of 1000 items, c 1).
    let (ok, out, err) =
        argos(&["analyze", "acceptance", "--n", "50", "--c", "1", "--lot", "1000", "--ltpd", "0.05", "--exact"]);
    assert!(ok, "{err}");
    assert!(out.contains("0.27169"), "{out}");
    assert!(out.contains("Exact (hypergeometric) for a lot of 1000"), "{out}");
    let (ok, _, err) = argos(&["analyze", "acceptance", "--n", "50", "--c", "1", "--ltpd", "0.05", "--exact"]);
    assert!(!ok && err.contains("--lot"), "{err}");
    // A lot above the exact bound is refused, not computed.
    let (ok, _, err) = argos(&["analyze", "acceptance", "--n", "50", "--c", "1", "--lot", "1000000000000", "--exact"]);
    assert!(!ok && err.contains("at most 100000000"), "{err}");
}

#[test]
fn acceptance_sampling_without_exact_prints_the_plan_table_only() {
    // The large-lot run prints what it always did: no exact note, and no plan sentence.
    let (ok, out, err) = argos(&["analyze", "acceptance", "--n", "50", "--c", "1", "--lot", "1000"]);
    assert!(ok, "{err}");
    assert!(out.contains("AOQL") && !out.contains("Plan:") && !out.contains("Exact"), "{out}");
}

/// `analyze mixture-design` (T386): a simplex centroid for two totals with lower bounds.
#[test]
fn mixture_design_for_two_totals() {
    let dir = scratch("mixture");
    let path = dir.join("m.csv");
    std::fs::write(
        &path, "y
1
",
    )
    .unwrap();
    let file = path.to_str().unwrap();
    let (ok, out, err) = argos(&[
        "analyze",
        "mixture-design",
        file,
        "--y",
        "y",
        "--components",
        "3",
        "--centroid-design",
        "--totals",
        "1,100",
        "--lower",
        "0.1,0,0",
        "--no-randomize",
    ]);
    assert!(ok, "{err}");
    assert!(out.contains("3-component simplex centroid: 7 blends, totals 1, 100") && out.contains("A >= 0.1"), "{out}");
    let (ok, _, err) = argos(&["analyze", "mixture-design", file, "--y", "y", "--lower", "0.6,0.5,0"]);
    assert!(!ok && err.contains("nothing to vary"), "{err}");
}

/// `analyze monte-carlo` (T393): inputs through a formula, summary, capability and sensitivity.
#[test]
fn monte_carlo_summarises_the_output() {
    let dir = scratch("monte-carlo");
    let path = dir.join("m.csv");
    std::fs::write(&path, "y\n1\n").unwrap();
    let file = path.to_str().unwrap();
    let (ok, out, err) = argos(&[
        "analyze",
        "monte-carlo",
        file,
        "--y",
        "y",
        "--input",
        "a=normal(10,0.1)",
        "--input",
        "b=uniform(1.9,2.1)",
        "--formula",
        "a*b",
        "--samples",
        "3000",
        "--lsl",
        "19",
        "--usl",
        "21",
    ]);
    assert!(ok, "{err}");
    assert!(out.contains("Output = a*b") && out.contains("Cp = ") && out.contains("follows b most"), "{out}");
    let (ok, _, err) =
        argos(&["analyze", "monte-carlo", file, "--y", "y", "--input", "a=gamma(1,2)", "--formula", "a"]);
    assert!(!ok && err.contains("unknown distribution"), "{err}");
    // T490: the optimisation moves a's centre so the product (b about 2) sits in the middle of 19..23.
    let (ok, out, err) = argos(&[
        "analyze",
        "monte-carlo",
        file,
        "--y",
        "y",
        "--input",
        "a=normal(10,0.1)",
        "--input",
        "b=uniform(1.9,2.1)",
        "--formula",
        "a*b",
        "--samples",
        "3000",
        "--lsl",
        "19",
        "--usl",
        "23",
        "--optimize",
        "a=9:12",
    ]);
    assert!(ok, "{err}");
    assert!(out.contains("Output at the optimum") && out.contains("Optimum for the highest Cpk"), "{out}");
    assert!(out.contains("a = 10.5") && out.contains("gives Cpk"), "{out}");
    let (ok, out, err) = argos(&[
        "analyze",
        "monte-carlo",
        file,
        "--y",
        "y",
        "--input",
        "a=normal(10,0.1)",
        "--formula",
        "a*2",
        "--optimize",
        "a=5:15",
        "--aim",
        "25",
    ]);
    assert!(ok, "{err}");
    assert!(out.contains("Optimum for a mean of 25 with the least spread") && out.contains("a = 12.5"), "{out}");
    // T496: correlated inputs.
    let (ok, out, err) = argos(&[
        "analyze",
        "monte-carlo",
        file,
        "--y",
        "y",
        "--input",
        "a=normal(10,0.1)",
        "--input",
        "b=uniform(1.9,2.1)",
        "--formula",
        "a*b",
        "--correlation",
        "a,b=0.7",
        "--no-graph",
    ]);
    assert!(ok && out.contains("Correlated inputs") && out.contains("a and b 0.7"), "{err} {out}");
    let (ok, _, err) = argos(&[
        "analyze",
        "monte-carlo",
        file,
        "--y",
        "y",
        "--input",
        "a=normal(10,0.1)",
        "--formula",
        "a",
        "--correlation",
        "a,c=0.5",
    ]);
    assert!(!ok && err.contains("c is not one of the inputs"), "{err}");
}

/// A chosen reference level of a text covariate (T524) in Life Data Regression and Cox.
#[test]
fn a_text_covariate_takes_a_chosen_reference_level() {
    let dir = scratch("factor-reference");
    let path = dir.join("f.csv");
    let mut text = String::from(
        "g,t,c
",
    );
    for i in 0..36 {
        let g = ["low", "mid", "high"][i % 3];
        let t = (2.0 + [0.0, -0.4, -0.8][i % 3] + 0.3 * (i as f64 * 1.9).sin()).exp();
        text.push_str(&format!(
            "{g},{t},{}
",
            u8::from(i % 7 == 3)
        ));
    }
    std::fs::write(&path, text).unwrap();
    let file = path.to_str().unwrap();
    for tool in ["lifereg", "cox"] {
        let (ok, out, err) = argos(&["analyze", tool, file, "--y", "g,t,c", "--reference", "mid"]);
        assert!(ok, "{tool}: {err}");
        assert!(out.contains("g against mid") && out.contains("g: high") && out.contains("g: low"), "{tool}: {out}");
        let (ok, _, err) = argos(&["analyze", tool, file, "--y", "g,t,c", "--reference", "medium"]);
        assert!(!ok && err.contains("medium"), "{tool}: {err}");
        // T526: the time column read as a number covariate is refused as a factor name when not chosen.
        let (ok, _, err) = argos(&["analyze", tool, file, "--y", "g,t,c", "--as-factor", "x"]);
        assert!(!ok && err.contains("\"x\""), "{tool}: {err}");
    }
    // A numeric covariate as a factor: d holds the codes 1, 2, 3 of the groups.
    let path = dir.join("d.csv");
    let mut text = String::from(
        "d,t,c
",
    );
    for i in 0..36 {
        let t = (2.0 + [0.0, -0.4, -0.8][i % 3] + 0.3 * (i as f64 * 1.9).sin()).exp();
        text.push_str(&format!(
            "{},{t},{}
",
            i % 3 + 1,
            u8::from(i % 7 == 3)
        ));
    }
    std::fs::write(&path, text).unwrap();
    let (ok, out, err) = argos(&["analyze", "cox", path.to_str().unwrap(), "--y", "d,t,c", "--as-factor", "d"]);
    assert!(ok && out.contains("d: 2") && out.contains("d: 3") && out.contains("d against 1"), "{err} {out}");
    // An interaction of the factor with a numeric covariate (T527).
    let path = dir.join("i.csv");
    let mut text = String::from(
        "g,x,t,c
",
    );
    for i in 0..36 {
        let g = ["low", "mid", "high"][i % 3];
        let x = (i as f64 * 0.37).sin();
        let t = (2.0 + [0.0, -0.4, -0.8][i % 3] + 0.5 * x + 0.3 * (i as f64 * 1.9).sin()).exp();
        text.push_str(&format!(
            "{g},{x},{t},{}
",
            u8::from(i % 7 == 3)
        ));
    }
    std::fs::write(&path, text).unwrap();
    let (ok, out, err) =
        argos(&["analyze", "lifereg", path.to_str().unwrap(), "--y", "g,x,t,c", "--interaction", "g*x"]);
    assert!(ok && out.contains("g: low * ") && out.contains("g: mid * "), "{err} {out}");
}

/// Origin's End Points Weighted baseline (T328): `--baseline end-points-weighted` with `--end-points`.
#[test]
fn end_points_weighted_baseline_runs_from_the_command_line() {
    let dir = scratch("epw");
    let mut text = String::from("x,y\n");
    for k in 0..401 {
        let x = k as f64 * 0.05;
        text.push_str(&format!("{x},{}\n", 0.2 + 0.01 * x + 0.002 * x * x + (-(x - 10.0) * (x - 10.0)).exp()));
    }
    let data = dir.join("epw.csv");
    std::fs::write(&data, text).unwrap();
    let path = data.to_str().unwrap();
    let (ok, stdout, stderr) =
        argos(&["analyze", "peaks", path, "--baseline-goal", "create", "--baseline", "end-points-weighted"]);
    assert!(ok, "stderr: {stderr}");
    assert!(stdout.contains("79 anchor points of the end stretches"), "{stdout}");
    let (ok, _, stderr) = argos(&[
        "analyze",
        "peaks",
        path,
        "--baseline-goal",
        "create",
        "--baseline",
        "end-points-weighted",
        "--end-points",
        "0",
    ]);
    assert!(!ok && stderr.contains("--end-points"), "{stderr}");
}

/// T790: t-tests on rows; t and p of scipy ttest_ind and ttest_rel for the first row.
#[test]
fn rowttest_writes_one_test_per_row() {
    let dir = scratch("rowttest");
    let file = dir.join("genes.csv");
    std::fs::write(&file, "probe,c1,c2,c3,t1,t2,t3\ng1,5.1,4.8,6.0,4.0,4.4,3.9\ng2,3.2,,4.1,5.0,5.3,\n").unwrap();
    let file = file.to_str().unwrap();
    let out_file = dir.join("out.csv");
    let (ok, out, err) = argos(&[
        "analyze",
        "rowttest",
        file,
        "--y",
        "c1,c2,c3",
        "--second",
        "t1,t2,t3",
        "--show",
        "t,p,sig",
        "--export",
        out_file.to_str().unwrap(),
    ]);
    assert!(ok, "{err}");
    assert!(out.contains("Welch t") && out.contains("Two-sample t-test on rows"), "{out}");
    let text = std::fs::read_to_string(&out_file).unwrap();
    assert!(text.contains("t-statistic") && text.contains("Welch Sig"), "{text}");
    // Row 1: (5.1, 4.8, 6.0) against (4.0, 4.4, 3.9): scipy ttest_ind gives t = 3.064524, p = 0.037493 (pooled).
    assert!(text.contains("3.06452") && text.contains("0.03749"), "{text}");

    let (ok, out, err) =
        argos(&["analyze", "rowttest", file, "--y", "c1,c2,c3", "--second", "t1,t2,t3", "--paired", "--tail", "upper"]);
    assert!(ok, "{err}");
    assert!(out.contains("Pair-sample t-test on rows") && !out.contains("Welch"), "{out}");
    let (ok, _, err) = argos(&["analyze", "rowttest", file, "--y", "c1,c2,c3", "--second", "t1,t2", "--paired"]);
    assert!(!ok && err.contains("equal width"), "{err}");
    let (ok, _, err) = argos(&["analyze", "rowttest", file, "--second", "t1,t2"]);
    assert!(!ok && err.contains("first group with --y"), "{err}");
    let (ok, _, err) = argos(&["analyze", "rowttest", file, "--y", "c1,c2", "--second", "t1,t2", "--show", "q"]);
    assert!(!ok && err.contains("unknown output"), "{err}");
}

/// An exact season prints no rounding noise where the index is 0 (T776).
#[test]
fn an_exact_season_prints_no_rounding_noise() {
    let dir = scratch("decompose-exact");
    let path = dir.join("season.csv");
    let mut text = String::from("t,v\n");
    for i in 0..24 {
        let v = 100.0 + 3.0 * f64::from(i) + 10.0 * (std::f64::consts::TAU * f64::from(i) / 12.0).sin();
        text.push_str(&format!("{i},{v}\n"));
    }
    std::fs::write(&path, text).unwrap();
    let file = path.to_str().unwrap();
    for method in [&[][..], &["--method", "classical"], &["--stl"]] {
        let mut args = vec!["analyze", "decompose", file, "--y", "v", "--period", "12", "--no-graph"];
        args.extend(method);
        let (ok, out, err) = argos(&args);
        assert!(ok, "{err}");
        assert!(!out.contains("e-1"), "{method:?} {out}");
    }
}

/// T29: the points of the score plot are labelled from a text column or from the row numbers, and the two
/// options do not go together.
#[test]
fn principal_component_labels_come_from_a_column_or_the_row_numbers() {
    let dir = scratch("pca-labels");
    let path = dir.join("table.csv");
    let rows = "1,2.3,3,s1\n2,3.9,1,s2\n3,6.4,4,s3\n4,7.8,1,s4\n5,10.4,5,s5\n6,11.9,9,s6\n7,14.2,2,s7\n8,15.8,6,s8\n";
    std::fs::write(&path, format!("a,b,c,name\n{rows}")).unwrap();
    let file = path.to_str().unwrap();
    let names: Vec<String> = (1..=8).map(|i| format!("s{i}")).collect();
    let observations = |save: &std::path::Path| -> Vec<String> {
        let project = argos_io::project_file::load(save).unwrap();
        let sheet = project.workbooks().next().unwrap().sheets.last().unwrap();
        let column = sheet.columns.iter().find(|c| c.long_name == "Observation").expect("an Observation column");
        match &column.data {
            argos_core::column::ColumnData::Text(v) => v.to_vec(),
            other => panic!("text expected: {other:?}"),
        }
    };
    let by_name = dir.join("by-name.argos");
    let (ok, _, err) = argos(&[
        "analyze",
        "pca",
        file,
        "--y",
        "a,b,c",
        "--score-plot",
        "--label-column",
        "name",
        "--save",
        by_name.to_str().unwrap(),
    ]);
    assert!(ok, "{err}");
    assert_eq!(observations(&by_name), names);
    let by_row = dir.join("by-row.argos");
    let (ok, _, err) = argos(&[
        "analyze",
        "pca",
        file,
        "--y",
        "a,b,c",
        "--score-plot",
        "--label-rows",
        "--save",
        by_row.to_str().unwrap(),
    ]);
    assert!(ok, "{err}");
    assert_eq!(observations(&by_row), (1..=8).map(|i| i.to_string()).collect::<Vec<_>>());
    let (ok, _, err) = argos(&["analyze", "pca", file, "--y", "a,b,c", "--label-rows", "--label-column", "name"]);
    assert!(!ok && err.contains("--label-rows"), "{err}");
    let (ok, _, err) = argos(&["analyze", "pca", file, "--y", "a,b,c", "--score-plot", "--label-column", "nope"]);
    assert!(!ok, "an unknown column is refused: {err}");
}

/// A numeric label column is not a variable: without --y the PCA uses the other Y columns (the first
/// column of the CSV is X), so the scores equal those of --y b,c.
#[test]
fn a_numeric_label_column_is_not_analysed_without_y() {
    let dir = scratch("pca-numeric-label");
    let path = dir.join("table.csv");
    let rows = "2.3,3,0.3,0.841470985\n3.9,1,0.9,0.666666667\n6.4,4,0.1,1\n7.8,1,0.7,10\n10.4,5,0.5,0.5\n11.9,9,0.2,3\n14.2,2,0.8,4\n15.8,6,0.4,5\n";
    std::fs::write(&path, format!("a,b,c,id\n{rows}")).unwrap();
    let file = path.to_str().unwrap();
    let scores = |extra: &[&str], save: &std::path::Path| -> Vec<(String, Vec<f64>)> {
        let mut args = vec!["analyze", "pca", file];
        args.extend(extra);
        args.extend(["--score-plot", "--label-column", "id", "--save", save.to_str().unwrap()]);
        let (ok, _, err) = argos(&args);
        assert!(ok, "{err}");
        let project = argos_io::project_file::load(save).unwrap();
        let sheet = project.workbooks().next().unwrap().sheets.last().unwrap();
        sheet
            .columns
            .iter()
            .filter(|c| c.long_name.starts_with("Principal Component"))
            .map(|c| match &c.data {
                argos_core::column::ColumnData::Numeric(v) => (c.long_name.clone(), v.to_vec()),
                other => panic!("numeric expected: {other:?}"),
            })
            .collect()
    };
    let default = scores(&[], &dir.join("default.argos"));
    let explicit = scores(&["--y", "b,c"], &dir.join("explicit.argos"));
    assert!(!default.is_empty());
    assert_eq!(default, explicit, "the id column is not a variable of the PCA");
}

#[test]
fn the_means_comparison_plot_of_the_one_way_anova_from_the_command_line() {
    // T840: the reference example P, Q, R (scipy's Tukey HSD); the report gets the plot's columns after the table's.
    let dir = scratch("comparison-plot");
    let file = dir.join("pqr.csv");
    std::fs::write(&file, "P,Q,R\n10,12,14\n11,13,15\n12,14,16\n13,15,17.5\n").unwrap();
    let file = file.to_str().unwrap();
    let export = dir.join("report.csv");
    let (ok, _, err) = argos(&[
        "analyze",
        "anova",
        file,
        "--y",
        "P,Q,R",
        "--means-comparison-plot",
        "--export",
        export.to_str().unwrap(),
    ]);
    assert!(ok, "{err}");
    let sheet = std::fs::read_to_string(&export).unwrap();
    assert!(sheet.contains("Means Comparison Plot (Tukey): Factor"), "the plot's block is in the report");
    // Without the option the report has no such block.
    let plain = dir.join("plain.csv");
    let (ok, _, err) = argos(&["analyze", "anova", file, "--y", "P,Q,R", "--export", plain.to_str().unwrap()]);
    assert!(ok, "{err}");
    assert!(!std::fs::read_to_string(&plain).unwrap().contains("Means Comparison Plot"));
    // Without a means comparison there is nothing to plot: refused.
    let (ok, _, err) =
        argos(&["analyze", "anova", file, "--y", "P,Q,R", "--comparison", "none", "--means-comparison-plot"]);
    assert!(!ok && err.contains("the means comparison plot needs a means comparison"), "{err}");
}
