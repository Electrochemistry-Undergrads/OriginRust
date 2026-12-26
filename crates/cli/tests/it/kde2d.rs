//! `argos plot -t kde-2d` (T782): the 2D kernel density of one Y column against its X column.

use argos_core::graph::{FieldKind, PlotKind};
use argos_core::kde2d::{Kde2dDensity, Kde2dMethod, Kde2dPoints, Kde2dStyle};
use std::path::PathBuf;
use std::process::Command;

fn argos(args: &[&str]) -> (bool, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_argos")).args(args).output().expect("the program starts");
    (out.status.success(), String::from_utf8_lossy(&out.stderr).into_owned())
}

/// A folder with `d.csv`: 200 points, X from 0 to 10.
fn data(tag: &str) -> (PathBuf, String) {
    let dir = std::env::temp_dir().join(format!("argos-cli-kde2d-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut text = String::from("x,y,z\n");
    for i in 0..200 {
        text.push_str(&format!("{},{},{}\n", (i * 37 % 101) as f64 / 10.0, (i * 53 % 97) as f64 / 7.0, i));
    }
    let csv = dir.join("d.csv");
    std::fs::write(&csv, text).unwrap();
    let csv = csv.to_str().unwrap().to_string();
    (dir, csv)
}

fn style(project: &argos_core::Project) -> Kde2dStyle {
    let plot = &project.graphs().next().unwrap().layers[0].plots[0];
    assert_eq!(plot.kind, PlotKind::Kde2d);
    plot.decor.kde2d.unwrap()
}

#[test]
fn the_options_reach_the_plot_and_change_a_saved_one() {
    let (dir, csv) = data("options");
    let (svg, saved) = (dir.join("o.svg"), dir.join("p.argos"));
    let (svg, saved) = (svg.to_str().unwrap(), saved.to_str().unwrap());
    let (ok, e) = argos(&["plot", &csv, "-t", "kde-2d", "-y", "y", "-o", svg, "--save", saved]);
    assert!(ok, "{e}");
    assert_eq!(style(&argos_io::project_file::load(saved.as_ref()).unwrap()), Kde2dStyle::default());
    let picture = std::fs::read_to_string(svg).unwrap();
    assert!(picture.contains("0.000") && !picture.contains("#FF0000"), "a colour scale and no points");

    let args = "--kde-method thumb --kde-density binned --kde-grid 40 --kde-points 6 --kde-interpolate --kde-type image \
                --kde-x-min -4 --kde-x-max 14 --kde-y-min -5 --kde-y-max 18 --kde-matrix";
    let changed = dir.join("q.argos");
    let changed = changed.to_str().unwrap();
    let mut all = vec!["plot", saved, "--graph", "Graph1", "-o", svg, "--save", changed];
    all.extend(args.split_whitespace());
    let (ok, e) = argos(&all);
    assert!(ok, "{e}");
    let project = argos_io::project_file::load(changed.as_ref()).unwrap();
    let wanted = Kde2dStyle {
        method: Kde2dMethod::RuleOfThumb,
        density: Kde2dDensity::Binned,
        grid: 40,
        x_min: Some(-4.0),
        x_max: Some(14.0),
        y_min: Some(-5.0),
        y_max: Some(18.0),
        points: Kde2dPoints::Lowest(6),
        interpolate: true,
        kind: FieldKind::Cells,
        fourth_root: true,
        scale: true,
    };
    assert_eq!(style(&project), wanted);
    let sheet = &project.matrix_books().next().unwrap().sheets[0];
    assert_eq!((sheet.rows, sheet.cols, sheet.x_from, sheet.y_to), (40, 40, -4.0, 18.0));
    // The density over the whole range sums to about 1.
    let cell = (18.0 / 39.0) * (23.0 / 39.0);
    let total = sheet.values().iter().sum::<f64>() * cell;
    assert!((total - 1.0).abs() < 0.01, "{total}");
}

#[test]
fn what_does_not_fit_is_refused_with_the_reason() {
    let (dir, csv) = data("refused");
    let svg = dir.join("o.svg");
    let svg = svg.to_str().unwrap();
    for (args, reason) in [
        ("-t kde-2d", "one Y column"),
        ("-t kde-2d -y y --y2 z", "right Y axis"),
        ("-t kde-2d -y y --panels stack", "--panels"),
        ("-t kde-2d -y y --kde-grid 3", "from 4 to 512"),
        ("-t kde-2d -y y --kde-points some", "--kde-points"),
        ("-t kde-2d -y y --kde-method scott", "bivariate or thumb"),
        ("-t kde-2d -y y --kde-density fast", "exact or binned"),
        ("-t kde-2d -y y --kde-type surface", "contour or image"),
        ("-t kde-2d -y y --kde-x-min 50", "below its maximum"),
        ("-t kde-2d -y y --kde-x-min 1000 --kde-x-max 2000", "0 at every grid point"),
        ("-t scatter -y y --kde-grid 40", "-t kde-2d"),
        ("-t scatter -y y --kde-matrix", "-t kde-2d"),
    ] {
        let mut all = vec!["plot", csv.as_str(), "-o", svg];
        all.extend(args.split_whitespace());
        let (ok, e) = argos(&all);
        assert!(!ok && e.contains(reason), "{args}: {e}");
        assert!(!std::path::Path::new(svg).exists(), "{args}");
    }
}

/// `argos export` takes the same options for the graphs it draws.
#[test]
fn export_draws_with_the_options_and_refuses_wrong_ones() {
    let (dir, csv) = data("export");
    let file = |name: &str| dir.join(name).to_str().unwrap().to_string();
    let (saved, line, plain, styled) = (file("p.argos"), file("line.argos"), file("e0.svg"), file("e1.svg"));
    let make = |template: &str, to: &str| {
        let (ok, e) = argos(&["plot", &csv, "-t", template, "-y", "y", "-o", &file("made.svg"), "--save", to]);
        assert!(ok, "{e}");
    };
    make("kde-2d", &saved);
    make("line", &line);
    let export = |project: &str, to: &str, args: &str| {
        let mut all = vec!["export", project, "-o", to];
        all.extend(args.split_whitespace());
        argos(&all)
    };
    assert!(export(&saved, &plain, "").0);
    let (ok, e) = export(&saved, &styled, "--kde-grid 8 --kde-points all --kde-method thumb");
    assert!(ok, "{e}");
    let red = |f: &str| std::fs::read_to_string(f).unwrap().matches("#FF0000").count();
    assert!(red(&plain) == 0 && red(&styled) > 0);
    let refused = file("e2.svg");
    for (project, args, reason) in [
        (&saved, "--kde-grid 9999", "from 4 to 512"),
        (&saved, "--kde-type nonsense", "contour or image"),
        (&saved, "--kde-matrix", "--save"),
        (&line, "--kde-grid 8", "2D kernel density"),
        (&line, "--kde-matrix", "--save"),
    ] {
        let (ok, e) = export(project, &refused, args);
        assert!(!ok && e.contains(reason), "{args}: {e}");
        assert!(!std::path::Path::new(&refused).exists(), "{args}");
    }
}

/// A graph as it was saved before T782: the density has no settings and its points are a scatter plot.
#[test]
fn the_options_take_over_the_points_of_an_old_graph() {
    let (dir, csv) = data("old");
    let file = |name: &str| dir.join(name).to_str().unwrap().to_string();
    let (saved, changed, svg) = (file("p.argos"), file("q.argos"), file("o.svg"));
    let (ok, e) = argos(&["plot", &csv, "-t", "kde-2d", "-y", "y", "-o", &svg, "--save", &saved]);
    assert!(ok, "{e}");
    let mut project = argos_io::project_file::load(saved.as_ref()).unwrap();
    let (graph, y) = project.graphs().map(|g| (g.id, g.layers[0].plots[0].y)).next().unwrap();
    project.add_plot(graph, 0, y).unwrap();
    let plots = &mut project.graph_mut(graph).unwrap().layers[0].plots;
    plots[0].decor.kde2d = None;
    plots[1].kind = PlotKind::Scatter;
    plots[1].symbol.color = argos_core::Color::rgb(1, 2, 3);
    argos_io::project_file::save(&project, saved.as_ref()).unwrap();
    for (args, points) in [(["--kde-points", "5"], Kde2dPoints::Lowest(5)), (["--kde-grid", "20"], Kde2dPoints::All)] {
        let mut all = vec!["plot", &saved, "--graph", "Graph1", "-o", &svg, "--save", &changed];
        all.extend(args);
        let (ok, e) = argos(&all);
        assert!(ok, "{e}");
        let project = argos_io::project_file::load(changed.as_ref()).unwrap();
        assert_eq!(style(&project).points, points);
        let plots = &project.graphs().next().unwrap().layers[0].plots;
        assert_eq!((plots.len(), plots[0].symbol.color), (1, argos_core::Color::rgb(1, 2, 3)));
    }
}
