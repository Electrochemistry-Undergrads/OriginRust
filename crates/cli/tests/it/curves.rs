//! `argos analyze average`, `intersect` and `polygon-area` on small files.

use std::path::{Path, PathBuf};
use std::process::Command;

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("argos-cli-curves-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn file(dir: &Path, text: &str) -> PathBuf {
    let path = dir.join("data.csv");
    std::fs::write(&path, text).unwrap();
    path
}

fn argos(args: &[&str]) -> (bool, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_argos")).args(args).output().expect("the program starts");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

#[test]
fn average_writes_the_mean_sheet() {
    let dir = scratch("average");
    let data = file(&dir, "x,a,b\nV,A,A\n0,0,2\n1,1,3\n2,2,4\n");
    let export = dir.join("mean.csv");
    let (ok, stdout, stderr) = argos(&[
        "analyze",
        "average",
        data.to_str().unwrap(),
        "--x",
        "same",
        "--sd",
        "--count",
        "--export",
        export.to_str().unwrap(),
    ]);
    assert!(ok, "stderr: {stderr}");
    assert!(stdout.contains("AverageResult1"), "{stdout}");
    let rows: Vec<String> = std::fs::read_to_string(&export).unwrap().lines().map(str::to_string).collect();
    assert!(rows.iter().any(|r| r.starts_with("1,2,")), "{rows:?}");
    // The mean of 0..2 and 2..4 is 1..3, the SD is sqrt(2) everywhere, n = 2.
    assert!(rows.iter().any(|r| r.starts_with("2,3,1.41421356")), "{rows:?}");
}

#[test]
fn intersect_needs_two_curves_and_lists_the_point() {
    let dir = scratch("intersect");
    let data = file(&dir, "x,up,down,third\n,,,\n0,0,4,1\n4,4,0,1\n");
    let (ok, _, stderr) = argos(&["analyze", "intersect", data.to_str().unwrap()]);
    assert!(!ok && stderr.contains("exactly two"), "{stderr}");
    let export = dir.join("pts.csv");
    let (ok, stdout, stderr) =
        argos(&["analyze", "intersect", data.to_str().unwrap(), "-y", "up,down", "--export", export.to_str().unwrap()]);
    assert!(ok, "stderr: {stderr}");
    assert!(stdout.contains("1 point"), "{stdout}");
    // T322: the columns go to the end of the input sheet: row 1 is x, up, down, third, then 2, 2.
    let text = std::fs::read_to_string(&export).unwrap();
    assert!(text.lines().any(|r| r.ends_with(",2,2")), "{text}");
}

#[test]
fn polygon_area_prints_the_table() {
    let dir = scratch("polygon");
    let data = file(&dir, "x,y\nV,A\n0,0\n2,0\n2,3\n0,3\n");
    let (ok, stdout, stderr) = argos(&["analyze", "polygon-area", data.to_str().unwrap()]);
    assert!(ok, "stderr: {stderr}");
    assert!(stdout.contains("Area") && stdout.contains("PolygonArea1"), "{stdout}");
    let line = stdout.lines().find(|l| l.starts_with("B:")).expect("a row for column B");
    let cells: Vec<&str> = line.split_whitespace().collect();
    assert_eq!(cells[2], "6", "{line}");
}

#[test]
fn xyz_area_prints_the_surface_area_of_the_x_y_z_columns() {
    let dir = scratch("xyzarea");
    let data = file(
        &dir,
        "x,y,z
0,0,0
1,0,2
0,1,3
1,1,5
",
    );
    let (ok, stdout, stderr) = argos(&["analyze", "xyz-area", data.to_str().unwrap()]);
    assert!(ok, "stderr: {stderr}");
    assert!(stdout.contains("Area") && stdout.contains("XYZArea1"), "{stdout}");
    assert!(stdout.contains("3.74165738677394"), "sqrt(14): {stdout}");
    // Two points are not a surface.
    let few = file(
        &dir,
        "x,y,z
0,0,0
1,1,1
",
    );
    let (ok, _, stderr) = argos(&["analyze", "xyz-area", few.to_str().unwrap()]);
    assert!(!ok && stderr.contains("at least three"), "{stderr}");
}

#[test]
fn average_on_a_cycle_is_sorted_by_x_or_averaged_row_by_row_on_a_shared_x() {
    let dir = scratch("cycle");
    // Two scans with their own, turning X: the turning one is sorted by X, as Origin's avecurves (T325).
    let data = file(&dir, "x1,a,x2,b\n,,,\n0,0,0,0\n1,1,0.5,1\n0,2,1,2\n");
    let (ok, _, stderr) = argos(&["analyze", "average", data.to_str().unwrap(), "-y", "a,b"]);
    assert!(ok, "{stderr}");
    // The same scans on a shared X are averaged row by row, turning included.
    let shared = file(&dir, "x,a,b\n,,\n0,0,2\n1,1,3\n0,2,4\n");
    let (ok, stdout, stderr) = argos(&["analyze", "average", shared.to_str().unwrap(), "--x", "same"]);
    assert!(ok && stdout.contains("3 X values"), "{stdout} {stderr}");
}

#[test]
fn average_same_x_help_says_every_x_value_of_every_curve() {
    // Curves with their own X are pooled: every X value of every curve is kept (Origin's avecurves,
    // T729; the pooling itself is tested in argos-core). The help must say so.
    let (ok, help, _) = argos(&["analyze", "average", "--help"]);
    let help = help.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(ok && help.contains("every X value of every curve, each averaged"), "{help}");
}

#[test]
fn average_takes_evenly_spaced_points_and_refuses_a_zero_reference() {
    let dir = scratch("even");
    let data = file(&dir, "x,a,b\n,,\n0,0,2\n1,1,3\n2,2,4\n");
    let export = dir.join("even.csv");
    let (ok, _, stderr) =
        argos(&["analyze", "average", data.to_str().unwrap(), "--points", "5", "--export", export.to_str().unwrap()]);
    assert!(ok, "{stderr}");
    assert_eq!(std::fs::read_to_string(&export).unwrap().lines().count(), 5 + 2, "5 rows under two header rows");
    let (ok, _, stderr) = argos(&["analyze", "average", data.to_str().unwrap(), "--reference-curve", "0"]);
    assert!(!ok && stderr.contains("counts from 1"), "{stderr}");
}

#[test]
fn merge_custom_trace_and_b_spline_averages() {
    let dir = scratch("methods");
    let data = file(&dir, "x,low,high\n,,\n0,,1\n1,10,11\n2,20,21\n3,30,31\n4,,41\n");
    let export = dir.join("out.csv");
    let run = |extra: &[&str]| {
        let mut args = vec!["analyze", "average", data.to_str().unwrap(), "-y", "low,high"];
        args.extend_from_slice(extra);
        args.extend_from_slice(&["--export", export.to_str().unwrap()]);
        let (ok, stdout, stderr) = argos(&args);
        let text = if ok { std::fs::read_to_string(&export).unwrap() } else { String::new() };
        let rows: Vec<String> = text.lines().skip(2).map(str::to_string).collect();
        (ok, stdout + &stderr, rows)
    };
    let (ok, log, rows) = run(&["--merge"]);
    assert!(ok && log.contains("merged into 8 points"), "{log}");
    assert_eq!(
        rows,
        ["0,1", "1,10", "1,11", "2,20", "2,21", "3,30", "3,31", "4,41"].map(str::to_string).to_vec().as_slice(),
        "{log}"
    );
    let (ok, log, rows) = run(&["--merge", "--sort", "none"]);
    assert!(ok && rows[0] == "1,10" && rows[3] == "0,1", "{log} {rows:?}");
    // y = 10x on 1..3 and 10x + 1 on 0..4, both continued: the mean is 10x + 0.5 from -1 to 5.
    let (ok, log, rows) = run(&["--x", "custom", "--x-min=-1", "--x-max", "5", "--points", "7", "--sd", "--sd2"]);
    assert!(ok, "{log}");
    assert!(rows[0].starts_with("-1,-9.5,") && rows[6].starts_with("5,50.5,"), "{rows:?}");
    let cells: Vec<f64> = rows[0].split(',').map(|c| c.parse().unwrap()).collect();
    assert!((cells[3] - 2.0 * cells[2]).abs() < 1e-12, "{cells:?}");
    for (extra, message) in [
        (&["--x", "custom", "--x-min", "4", "--x-max", "1"][..], "X Minimum must be below"),
        (&["--x-min", "1"][..], "need --x custom"),
        (&["--x", "trace", "--method", "akima"][..], "not the Akima"),
        (&["--x", "trace", "--method", "bspline"][..], "at least 4 points"),
        (&["--method", "bspline"][..], "four different X"),
        (&["--sort", "none"][..], "--sort needs --merge"),
        (&["--sort", "descending"][..], "--sort needs --merge"),
        (&["--sd", "--sort", "none"][..], "--sort needs --merge"),
        (&["--sd3", "--sort", "ascending"][..], "--sort needs --merge"),
        (&["--points", "5", "--sort", "none"][..], "--sort needs --merge"),
        (&["--method", "linear", "--sort", "descending"][..], "--sort needs --merge"),
        (&["--merge", "--sd"][..], "cannot be used with"),
        (&["--x", "same", "--tolerance=-1"][..], "tolerance"),
        (&["--x", "trace", "--points", "100000000000"][..], "points are too many, the most is 10000000"),
        (&["--points", "100000000000"][..], "points are too many, the most is 10000000"),
    ] {
        let (ok, log, _) = run(extra);
        assert!(!ok && log.contains(message), "{extra:?}: {log}");
    }
    let (ok, log, rows) = run(&["--x", "trace", "--points", "5"]);
    assert!(ok && rows.len() == 5, "{log} {rows:?}");
    assert!(!log.contains("of the curve moved"), "{log}");
    let flat = file(&dir, "x,a,b\n,,\n0,0,0\n1,0,1\n2,1,2\n3,2,3\n");
    let (ok, stdout, stderr) = argos(&["analyze", "average", flat.to_str().unwrap(), "-y", "a,b", "--x", "trace"]);
    assert!(ok && stdout.contains("B: the start of the curve moved"), "{stdout} {stderr}");
}

#[test]
fn interpolate_z_from_xy_reads_the_surface_at_the_places() {
    let dir = scratch("interpz");
    // Four points of the plane z = 2x + 3y + 1; the places (0.5, 0.5), (2, 1) and (3, 0) give 3.5, 8 and 7; the
    // third place has no X, so its row is empty.
    let data = file(&dir, "x,y,z,px,py\n,,,,\n0,0,1,0.5,0.5\n0,1,4,2,1\n1,0,3,,\n1,1,6,3,0\n");
    let project = dir.join("p.argos");
    let export = dir.join("i.csv");
    let (ok, _, stderr) = argos(&[
        "analyze",
        "interpolate-z",
        data.to_str().unwrap(),
        "-y",
        "x,y,z,px,py",
        "--method",
        "tps",
        "--smoothing",
        "0",
        "--save",
        project.to_str().unwrap(),
        "--export",
        export.to_str().unwrap(),
    ]);
    assert!(ok, "{stderr}");
    let text = std::fs::read_to_string(&export).unwrap();
    let header: Vec<&str> = text.lines().find(|l| l.contains("InterpolatedZ1")).unwrap().split(',').collect();
    let k = header.iter().position(|h| *h == "InterpolatedZ1").unwrap();
    // The line after the header is the comment row; then one row per place.
    let values: Vec<String> = text
        .lines()
        .skip_while(|l| !l.contains("InterpolatedZ1"))
        .skip(2)
        .take(4)
        .map(|l| l.split(',').nth(k).unwrap_or("").to_string())
        .collect();
    assert!((values[0].parse::<f64>().unwrap() - 3.5).abs() < 1e-9, "{values:?}");
    assert!((values[1].parse::<f64>().unwrap() - 8.0).abs() < 1e-9, "{values:?}");
    assert_eq!(values[2], "--", "a place without an X gives an empty cell: {values:?}");
    assert!((values[3].parse::<f64>().unwrap() - 7.0).abs() < 1e-9, "{values:?}");
    let (ok, _, stderr) = argos(&["analyze", "interpolate-z", data.to_str().unwrap(), "-y", "x,y,z"]);
    assert!(!ok && stderr.contains("five columns"), "{stderr}");
    let (ok, _, stderr) = argos(&[
        "analyze",
        "interpolate-z",
        data.to_str().unwrap(),
        "-y",
        "x,y,z,px,py",
        "--method",
        "tps",
        "--radius",
        "2",
    ]);
    assert!(!ok && stderr.contains("does not use --radius"), "{stderr}");
    let (ok, _, stderr) =
        argos(&["analyze", "interpolate-z", data.to_str().unwrap(), "-y", "x,y,z,px,py", "--method", "regular"]);
    assert!(!ok && stderr.contains("cannot be read between the points"), "{stderr}");
}

#[test]
fn xyz_trace_interpolation_and_crossing_deadtime() {
    let dir = scratch("xyztrace");
    let data = file(&dir, "x,y,z\n,,\n0,0,0\n1,2,2\n3,6,6\n");
    let project = dir.join("p.argos");
    let export = dir.join("t.csv");
    let (ok, _, stderr) = argos(&[
        "analyze",
        "xyz-trace-interp",
        data.to_str().unwrap(),
        "--points",
        "4",
        "--save",
        project.to_str().unwrap(),
        "--export",
        export.to_str().unwrap(),
    ]);
    assert!(ok, "{stderr}");
    let text = std::fs::read_to_string(&export).unwrap();
    assert!(text.contains("InterpolatedZ1") && text.lines().any(|l| l.ends_with(",3,6,6")), "{text}");
    let (ok, _, stderr) = argos(&["analyze", "xyz-trace-interp", data.to_str().unwrap(), "-y", "x,y"]);
    assert!(!ok && stderr.contains("three columns"), "{stderr}");
    // Crossings of 1 after the rows 1, 2, 3, ...: a deadtime of 2 rows keeps the first of each three.
    let zig = file(&dir, "x,y\n,\n0,0\n1,2\n2,0\n3,2\n4,0\n5,2\n6,0\n");
    let out = dir.join("c.csv");
    let run = |extra: &[&str]| {
        let mut args = vec!["analyze", "level-crossing", zig.to_str().unwrap(), "--level", "1", "--row", "left"];
        args.extend_from_slice(extra);
        args.extend_from_slice(&["--export", out.to_str().unwrap()]);
        argos(&args)
    };
    let (ok, stdout, stderr) = run(&["--deadtime", "2"]);
    assert!(ok && stdout.contains("reaches Y = 1 2 times"), "{stdout} {stderr}");
    let (ok, _, stderr) = run(&["--deadtime", "2", "--min-gap", "3"]);
    assert!(!ok && stderr.contains("must not be larger than the deadtime"), "{stderr}");
}
