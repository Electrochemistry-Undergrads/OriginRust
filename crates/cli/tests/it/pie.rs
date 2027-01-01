//! `argos plot -t pie-3d` and `-t pie-bw` (graphing spec 14.21).

use argos_core::graph::PlotKind;
use std::process::Command;

fn run(template: &str) -> (String, argos_core::Project) {
    let dir = std::env::temp_dir().join(format!("argos-cli-pie-{template}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let csv = dir.join("pie.csv");
    std::fs::write(&csv, "name,v\nA,3\nB,5\nC,2\nD,7\n").unwrap();
    let (svg, saved) = (dir.join("o.svg"), dir.join("p.argos"));
    let out = Command::new(env!("CARGO_BIN_EXE_argos"))
        .args([
            "plot",
            csv.to_str().unwrap(),
            "-t",
            template,
            "-o",
            svg.to_str().unwrap(),
            "--save",
            saved.to_str().unwrap(),
        ])
        .output()
        .expect("the program starts");
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    (std::fs::read_to_string(&svg).unwrap(), argos_io::project_file::load(&saved).unwrap())
}

#[test]
fn pie_3d_and_pie_bw_make_their_plot_kinds_and_pie_stays() {
    for (name, kind) in [("pie-3d", PlotKind::Pie3D), ("pie-bw", PlotKind::PieBw), ("pie", PlotKind::Pie)] {
        let (svg, project) = run(name);
        let layer = &project.graphs().next().unwrap().layers[0];
        assert_eq!(layer.plots[0].kind, kind, "{name}");
        assert!(svg.contains("17.65%"), "{name}");
    }
}

/// The pie options of T837 (`--pie-*`): they are saved in the project, and the wrong ones are refused.
#[test]
fn pie_geometry_options_are_saved_and_refused_when_wrong() {
    let dir = std::env::temp_dir().join(format!("argos-cli-pie-geometry-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let csv = dir.join("pie.csv");
    std::fs::write(&csv, "name,v\nA,3\nB,5\nC,2\nD,7\n").unwrap();
    let (svg, saved) = (dir.join("o.svg"), dir.join("p.argos"));
    let run = |args: &[&str]| {
        let mut a = vec!["plot", csv.to_str().unwrap()];
        a.extend(args.iter().copied());
        a.extend(["-o", svg.to_str().unwrap()]);
        let out = Command::new(env!("CARGO_BIN_EXE_argos")).args(&a).output().expect("the program starts");
        (out.status.success(), String::from_utf8_lossy(&out.stderr).to_string())
    };
    let (ok, e) = run(&[
        "-t",
        "pie-bw",
        "--pie-start",
        "75",
        "--pie-ccw",
        "--pie-view",
        "60",
        "--pie-thickness",
        "20",
        "--pie-explode",
        "2,4",
        "--pie-displacement",
        "20",
        "--save",
        saved.to_str().unwrap(),
    ]);
    assert!(ok, "{e}");
    let project = argos_io::project_file::load(&saved).unwrap();
    let p = &project.graphs().next().unwrap().layers[0].plots[0].pie;
    assert_eq!(p.start_azimuth_deg, Some(75.0));
    assert!(p.counter_clockwise);
    assert_eq!((p.view_angle_deg, p.thickness_pct, p.displacement_pct), (Some(60.0), Some(20.0), 20.0));
    assert_eq!(p.explode, vec![1, 3], "1-based rows 2 and 4 are stored 0-based");
    for (args, want) in [
        (vec!["-t", "pie-bw", "--pie-view", "5"], "--pie-view must be between 10 and 90"),
        (vec!["-t", "pie-bw", "--pie-view", "95"], "--pie-view must be between 10 and 90"),
        (vec!["-t", "pie-bw", "--pie-thickness", "120"], "--pie-thickness must be between 0 and 100"),
        (vec!["-t", "pie-bw", "--pie-displacement", "-1"], "--pie-displacement must be between 0 and 100"),
        (vec!["-t", "pie-bw", "--pie-start", "400"], "--pie-start must be between -360 and 360"),
        (vec!["-t", "pie-bw", "--pie-explode", "5"], "row 5 is not a slice"),
        (vec!["-t", "pie-bw", "--pie-explode", "9"], "row 9 is not a slice"),
        (vec!["-t", "pie-bw", "--pie-explode", "0"], "row 0 is not a slice"),
        (vec!["-t", "scatter", "--pie-view", "60"], "need -t pie, pie-3d or pie-bw"),
    ] {
        let (ok, e) = run(&args);
        assert!(!ok && e.contains(want), "{args:?}: {e}");
    }
}

/// The pie options refuse panels, an overlay of several files and --graph: they would be dropped without a word.
#[test]
fn pie_options_are_refused_with_panels_an_overlay_or_graph() {
    let dir = std::env::temp_dir().join(format!("argos-cli-pie-refuse-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let (a, b) = (dir.join("a.csv"), dir.join("b.csv"));
    std::fs::write(&a, "name,v\nA,3\nB,5\nC,2\n").unwrap();
    std::fs::write(&b, "name,v\nA,1\nB,2\nC,3\n").unwrap();
    let svg = dir.join("o.svg");
    let run = |extra: &[&str], inputs: &[&std::path::Path]| {
        let mut args: Vec<&str> = vec!["plot"];
        let names: Vec<String> = inputs.iter().map(|p| p.to_str().unwrap().to_string()).collect();
        args.extend(names.iter().map(String::as_str));
        args.extend(["-t", "pie", "--pie-view", "60"]);
        args.extend(extra.iter().copied());
        args.extend(["-o", svg.to_str().unwrap()]);
        let out = Command::new(env!("CARGO_BIN_EXE_argos")).args(&args).output().expect("the program starts");
        (out.status.success(), String::from_utf8_lossy(&out.stderr).to_string())
    };
    let (ok, e) = run(&["--panels", "stack"], &[&a]);
    assert!(!ok && e.contains("cannot be used with --panels"), "{e}");
    let (ok, e) = run(&[], &[&a, &b]);
    assert!(!ok && e.contains("cannot be used with --panels, an overlay or --graph"), "{e}");
    let (ok, e) = run(&["--graph", "Graph1"], &[&a]);
    assert!(!ok && e.contains("cannot be used with --panels, an overlay or --graph"), "{e}");
}

/// Plots A 3, B 5, C 2, D 7 with `extra` options: the SVG text, or the error of the command.
fn labelled(name: &str, extra: &[&str]) -> Result<String, String> {
    let dir = std::env::temp_dir().join(format!("argos-cli-pie-labels-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let csv = dir.join("pie.csv");
    std::fs::write(&csv, "name,v\nA,3\nB,5\nC,2\nD,7\n").unwrap();
    let svg = dir.join("o.svg");
    let out = Command::new(env!("CARGO_BIN_EXE_argos"))
        .args(["plot", csv.to_str().unwrap(), "-o", svg.to_str().unwrap()])
        .args(extra)
        .output()
        .expect("the program starts");
    if out.status.success() {
        Ok(std::fs::read_to_string(&svg).unwrap())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).into_owned())
    }
}

#[test]
fn pie_labels_choose_the_parts_of_each_label_and_a_wrong_list_is_refused() {
    // T837: the category and the value without the percentage: slice D reads "D, 7" (7 of 17 is 41.18 %).
    let svg = labelled("cv", &["-t", "pie-bw", "--pie-labels", "category,value"]).unwrap();
    assert!(svg.contains("D, 7") && !svg.contains("41.18%"), "category and value");
    // none: the slices have no labels at all.
    let svg = labelled("none", &["-t", "pie-bw", "--pie-labels", "none"]).unwrap();
    assert!(!svg.contains('%') && !svg.contains("D, 7"), "none");
    for (args, want) in [
        (vec!["-t", "pie-bw", "--pie-labels", "size"], "choose value, percent and category, comma-separated, or none"),
        (vec!["-t", "scatter", "--pie-labels", "value"], "need -t pie, pie-3d or pie-bw"),
    ] {
        let e = labelled("refused", &args).unwrap_err();
        assert!(e.contains(want), "{args:?}: {e}");
    }
}
