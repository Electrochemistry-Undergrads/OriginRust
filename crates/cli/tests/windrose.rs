//! `argos plot -t wind-rose-raw` (T807): the options of Wind Rose - Raw Data and its `WindRose` sheet.

use argos_core::Project;
use std::path::PathBuf;
use std::process::Command;

fn argos(args: &[&str]) -> (bool, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_argos")).args(args).output().expect("the program starts");
    (out.status.success(), String::from_utf8_lossy(&out.stderr).into_owned())
}

/// A folder with `w.csv`: directions and speeds, one of them calm.
fn data(tag: &str) -> (PathBuf, String) {
    let dir = std::env::temp_dir().join(format!("argos-cli-windrose-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let csv = dir.join("w.csv");
    std::fs::write(&csv, "Direction,Speed\n0,0\n90,7.6\n90,8.1\n45,10.6\n180,2\n").unwrap();
    let csv = csv.to_str().unwrap().to_string();
    (dir, csv)
}

fn labels(p: &Project) -> Vec<String> {
    p.graphs().next().unwrap().layers[0].plots.iter().map(|pl| pl.label.clone().unwrap()).collect()
}

#[test]
fn the_options_set_the_bands_and_the_sheet_is_saved() {
    let (dir, csv) = data("options");
    let (svg, saved) = (dir.join("w.svg"), dir.join("w.argos"));
    let (svg, saved) = (svg.to_str().unwrap(), saved.to_str().unwrap());
    let (ok, e) = argos(&[
        "plot",
        &csv,
        "-t",
        "wind-rose-raw",
        "-y",
        "Speed",
        "-o",
        svg,
        "--save",
        saved,
        "--wind-min",
        "7.5",
        "--wind-max",
        "10.5",
        "--wind-increment",
        "0.6",
        "--wind-subtotal",
        "--wind-calm-circle",
        "--wind-labels",
        "8",
    ]);
    assert!(ok, "{e}");
    let p = argos_io::project_file::load(saved.as_ref()).unwrap();
    // The legend of the example on OriginLab's page of plot_windrose.
    assert_eq!(labels(&p), ["7.5 - 8.1", "8.1 - 8.7", "8.7 - 9.3", "9.3 - 9.9", "9.9 - 10.5", ">= 10.5"]);
    assert_eq!(p.graphs().next().unwrap().layers[0].coords.polar().unwrap().hole, 0.15);
    let sheet = &p.workbooks().next().unwrap().sheets[1];
    assert_eq!((sheet.name.as_str(), sheet.columns.len()), ("WindRose1", 10));
    let calm = sheet.columns.last().unwrap();
    assert_eq!((calm.long_name.as_str(), calm.numeric().unwrap()[0]), ("Calm", 1.0));
    let drawn = std::fs::read_to_string(svg).unwrap();
    assert!(drawn.contains(">Calms: 1<") && drawn.contains(">NE<") && !drawn.contains(">NNE<"));

    let (ok, e) = argos(&[
        "plot",
        &csv,
        "-t",
        "wind-rose-raw",
        "-y",
        "Speed",
        "-o",
        svg,
        "--save",
        saved,
        "--wind-ends",
        "2 8",
        "--wind-percent",
        "--wind-to",
        "--wind-spoke",
        "paddle",
        "--wind-sectors",
        "4",
    ]);
    assert!(ok, "{e}");
    let p = argos_io::project_file::load(saved.as_ref()).unwrap();
    assert_eq!(labels(&p), ["0 - 2", "2 - 8", ">= 8"]);
    let sheet = &p.workbooks().next().unwrap().sheets[1];
    assert_eq!(sheet.columns[0].numeric().unwrap(), [0.0, 90.0, 180.0, 270.0]);
    // Blowing to: the rows from the east (7.6 and 8.1) go to the west, and so does 10.6 from 45 degrees, on the
    // boundary of two sectors.
    assert_eq!((sheet.columns[2].numeric().unwrap()[3], sheet.columns[3].numeric().unwrap()[3]), (20.0, 40.0));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn options_that_do_not_fit_are_refused_with_the_reason() {
    let (dir, csv) = data("refusals");
    let svg = dir.join("w.svg");
    let svg = svg.to_str().unwrap();
    for (extra, why) in [
        (vec!["-t", "line", "--wind-percent"], "wind-rose-raw"),
        (vec!["-t", "wind-rose-binned", "--wind-sectors", "8"], "wind-rose-raw"),
        (vec!["-t", "wind-rose-raw", "--wind-labels", "12"], "4, 8 or 16"),
        (vec!["-t", "wind-rose-raw", "--wind-increment", "1", "--wind-ends", "2"], "not both"),
        (vec!["-t", "wind-rose-raw", "--wind-ends", "2 x"], "x is not a number"),
        (vec!["-t", "wind-rose-raw", "--wind-spoke", "bar"], "sector or paddle"),
    ] {
        let mut args = vec!["plot", csv.as_str(), "-y", "Speed", "-o", svg];
        args.extend(extra);
        let (ok, e) = argos(&args);
        assert!(!ok && e.contains(why), "{args:?}: {e}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn data_with_no_usable_row_is_refused() {
    let (dir, _) = data("unusable");
    for (name, text) in [("text", "Direction,Speed\nN,1\nNE,3\n"), ("negative", "Direction,Speed\n0,-1\n90,-3\n")] {
        let (csv, svg) = (dir.join(format!("{name}.csv")), dir.join(format!("{name}.svg")));
        std::fs::write(&csv, text).unwrap();
        let (ok, e) =
            argos(&["plot", csv.to_str().unwrap(), "-t", "wind-rose-raw", "-y", "Speed", "-o", svg.to_str().unwrap()]);
        assert!(!ok && e.contains("no row has a direction") && !svg.exists(), "{name}: {e}");
    }
}
