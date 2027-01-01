//! `argos plot -t line --group COLUMN` (T224, Origin's plotgroup): one curve per value of the group column.

use std::path::PathBuf;
use std::process::Command;

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("argos-cli-plot-by-group-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn argos(args: &[&str]) -> (bool, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_argos")).args(args).output().expect("the program starts");
    (out.status.success(), String::from_utf8_lossy(&out.stderr).into_owned())
}

#[test]
fn a_line_graph_has_one_curve_per_group_value() {
    let dir = scratch("line");
    let csv = dir.join("d.csv");
    let mut text = String::from("t,Current,Cell\n");
    for (k, cell) in ["A", "B", "C"].iter().enumerate() {
        for i in 0..5 {
            text.push_str(&format!("{i},{},{cell}\n", f64::from(i) * (k as f64 + 1.0)));
        }
    }
    std::fs::write(&csv, text).unwrap();
    let (svg, saved) = (dir.join("o.svg"), dir.join("p.argos"));
    let args = [
        "plot",
        csv.to_str().unwrap(),
        "-t",
        "line",
        "-y",
        "Current",
        "--group",
        "Cell",
        "-o",
        svg.to_str().unwrap(),
        "--save",
        saved.to_str().unwrap(),
    ];
    let (ok, e) = argos(&args);
    assert!(ok, "{e}");
    let project = argos_io::project_file::load(&saved).unwrap();
    let layer = &project.graphs().next().unwrap().layers[0];
    assert_eq!(layer.plots.len(), 3, "one curve per cell");
    let book = project.workbooks().next().unwrap();
    let grouped = book.sheets.iter().find(|s| s.name.starts_with("Grouped")).expect("the Grouped sheet");
    let names: Vec<&str> = grouped
        .columns
        .iter()
        .filter(|c| c.designation == argos_core::Designation::Y)
        .map(|c| c.long_name.as_str())
        .collect();
    assert_eq!(names, ["A", "B", "C"]);
    let text = std::fs::read_to_string(&svg).unwrap();
    for t in [">A<", ">B<", ">C<"] {
        assert!(text.contains(t), "legend {t}");
    }
    let (ok, e) = argos(&["plot", csv.to_str().unwrap(), "-t", "line", "--group", "Nope", "-o", svg.to_str().unwrap()]);
    assert!(!ok && e.contains("Nope"), "{e}");
}

#[test]
fn grouped_marginal_box_charts_have_a_box_per_group_in_each_margin() {
    // T373 (Origin 2021b grouped marginal plots).
    let dir = scratch("marginal");
    let csv = dir.join("d.csv");
    let mut text = String::from("x,y,g\n");
    for (k, g) in ["A", "B"].iter().enumerate() {
        for i in 0..8 {
            text.push_str(&format!("{},{},{g}\n", f64::from(i) + k as f64 * 3.0, f64::from(i * i % 5) + k as f64));
        }
    }
    std::fs::write(&csv, text).unwrap();
    let (png, saved) = (dir.join("o.png"), dir.join("p.argos"));
    for template in ["marginal-box-charts", "marginal-histograms", "marginal-density-curves"] {
        let args = [
            "plot",
            csv.to_str().unwrap(),
            "-t",
            template,
            "-y",
            "y",
            "--group",
            "g",
            "-o",
            png.to_str().unwrap(),
            "--save",
            saved.to_str().unwrap(),
        ];
        let (ok, e) = argos(&args);
        assert!(ok, "{template}: {e}");
        let project = argos_io::project_file::load(&saved).unwrap();
        let graph = project.graphs().next().unwrap();
        assert_eq!(graph.layers.iter().map(|l| l.plots.len()).collect::<Vec<_>>(), [2, 2, 2], "{template}");
        assert_eq!(graph.layers[0].y_axis.title.as_deref(), Some("y"), "named after the Y column, not a group");
        assert!(std::fs::metadata(&png).unwrap().len() > 1000);
    }
}

#[test]
fn a_piper_diagram_names_its_samples_by_the_group_text_column() {
    let dir = scratch("piper");
    let csv = dir.join("d.csv");
    // Columns A to F are the composition, G the sample names; the second sample has no cations and is left out.
    std::fs::write(&csv, "3.1,1.0,0.5,2.0,1.0,3.0,Well1\n0,0,0,1,1,1,Spring\n1.2,0.5,0.2,1.0,1.0,1.0,River\n").unwrap();
    let (svg, saved) = (dir.join("o.svg"), dir.join("p.argos"));
    let mut args = vec!["plot", csv.to_str().unwrap(), "-t", "piper"];
    for c in ["A", "B", "C", "D", "E", "F"] {
        args.extend(["-y", c]);
    }
    args.extend(["--group", "G", "-o", svg.to_str().unwrap(), "--save", saved.to_str().unwrap()]);
    let (ok, e) = argos(&args);
    assert!(ok, "{e}");
    let text = std::fs::read_to_string(&svg).unwrap();
    assert!(text.contains(">Well1<") && text.contains(">River<"), "the samples are named in the legend");
    assert!(!text.contains(">Spring<"), "a sample left out of the diagram is not named");
    let project = argos_io::project_file::load(&saved).unwrap();
    let plot = &project.graphs().next().unwrap().layers[0].plots[0];
    assert!(plot.decor.piper.unwrap().sample_id.is_some());
}

#[test]
fn a_piper_diagram_without_numbers_or_with_a_right_axis_is_refused_and_writes_no_file() {
    let dir = scratch("piper-refused");
    let (words, numbers) = (dir.join("words.csv"), dir.join("numbers.csv"));
    std::fs::write(&words, "a,b,c,d,e,f,g\nh,i,j,k,l,m,n\n").unwrap();
    std::fs::write(&numbers, "3.1,1.0,0.5,2.0,1.0,3.0,Well1\n1.2,0.5,0.2,1.0,1.0,1.0,River\n").unwrap();
    let svg = dir.join("o.svg");
    let plot = |csv: &std::path::Path, columns: &str| {
        let mut args = vec!["plot", csv.to_str().unwrap(), "-t", "piper", "-o", svg.to_str().unwrap()];
        args.extend(columns.split(' '));
        argos(&args)
    };
    for group in ["", " --group G"] {
        let (ok, e) = plot(&words, &format!("-y A -y B -y C -y D -y E -y F{group}"));
        assert!(!ok && e.contains("have no numbers to plot") && !svg.exists(), "{group}: {e}");
        let (ok, e) = plot(&numbers, &format!("-y A -y B -y C --y2 D --y2 E --y2 F{group}"));
        assert!(!ok && e.contains("cannot have a right Y axis") && !svg.exists(), "{group}: {e}");
    }
}

/// Names typed into a new column of a project: the column is Text & Numeric, not Text.
#[test]
fn a_piper_diagram_takes_typed_names_of_a_saved_project() {
    use argos_core::{ColumnData, Designation};
    let dir = scratch("piper-typed");
    let (file, svg) = (dir.join("p.argos"), dir.join("o.svg"));
    let mut project = argos_core::Project::new();
    let book = project.add_workbook("Water");
    let site = project.add_column(book, 0, Designation::Y, ColumnData::default()).unwrap();
    let column = project.column_mut(site).unwrap();
    column.long_name = "site".into();
    column.set_cell_text(0, "Well 1");
    column.set_cell_text(1, "River");
    assert!(column.data.is_mixed());
    for k in 0..6 {
        let data = ColumnData::numeric(vec![1.0 + f64::from(k), 2.0]);
        project.add_column(book, 0, Designation::Y, data).unwrap();
    }
    argos_io::project_file::save(&project, &file).unwrap();
    let plot = |group: &str| {
        argos(&["plot", file.to_str().unwrap(), "-t", "piper", "--group", group, "-o", svg.to_str().unwrap()])
    };
    let (ok, e) = plot("B");
    assert!(!ok && e.contains("are a text column"), "numbers are no names: {e}");
    let (ok, e) = plot("site");
    assert!(ok, "{e}");
    let text = std::fs::read_to_string(&svg).unwrap();
    assert!(text.contains(">Well 1<") && text.contains(">River<"), "the samples are named in the legend");
}
