//! `argos plot -t line-series` (T82): the graph of Plot > Line + Symbol > Line Series, from the command line.

use argos_core::graph::Connect;
use std::process::Command;

fn csv(dir: &std::path::Path) -> std::path::PathBuf {
    let csv = dir.join("d.csv");
    std::fs::write(&csv, "x,a,b,n\n1,2,3,p\n2,4,1,q\n3,3,4,p\n4,5,2,q\n").unwrap();
    csv
}

#[test]
fn the_line_series_template_makes_the_helper_sheet_and_one_plot() {
    let dir = std::env::temp_dir().join(format!("argos-cli-line-series-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let (svg, saved) = (dir.join("o.svg"), dir.join("p.argos"));
    let out = Command::new(env!("CARGO_BIN_EXE_argos"))
        .args(["plot", csv(&dir).to_str().unwrap(), "-t", "line-series", "-y", "a", "-y", "b"])
        .args(["-o", svg.to_str().unwrap(), "--save"])
        .arg(&saved)
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    assert!(std::fs::read_to_string(&svg).unwrap().contains("<svg"));
    let project = argos_io::project_file::load(&saved).unwrap();
    let book = project.workbooks().next().unwrap();
    assert!(book.sheets.iter().any(|s| s.name == "LineSeries1"));
    let graph = project.graphs().next().unwrap();
    let layer = &graph.layers[0];
    assert_eq!(layer.plots.len(), 1);
    assert_eq!(layer.plots[0].line.connect, Connect::Segment2);
    assert_eq!(layer.x_axis.title.as_deref(), Some("Series"));
}

#[test]
fn a_line_series_of_one_column_is_refused_and_saves_nothing() {
    refused("one", &["-y", "a"], "two or more Y columns");
    // a text column does not count
    refused("text", &["-y", "a", "-y", "n"], "two or more Y columns");
}

#[test]
fn a_line_series_with_a_right_axis_a_group_or_panels_is_refused_and_saves_nothing() {
    refused("y2", &["-y", "a", "--y2", "b"], "Line Series cannot");
    refused("group", &["-y", "a", "-y", "b", "--group", "n"], "--group");
    refused("panels", &["-y", "a", "-y", "b", "--panels", "2x1"], "Line Series cannot");
}

/// Runs the template with these options: it must fail with `message` and save no project.
fn refused(name: &str, form: &[&str], message: &str) {
    let dir = std::env::temp_dir().join(format!("argos-cli-line-series-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let saved = dir.join("p.argos");
    let out = Command::new(env!("CARGO_BIN_EXE_argos"))
        .args(["plot", csv(&dir).to_str().unwrap(), "-t", "line-series"])
        .args(form)
        .args(["-o", dir.join("o.svg").to_str().unwrap(), "--save"])
        .arg(&saved)
        .output()
        .unwrap();
    assert!(!out.status.success(), "{form:?}");
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains(message), "{form:?}: {err}");
    assert!(!saved.exists(), "{form:?}");
}
