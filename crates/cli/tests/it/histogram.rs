//! `argos plot -t histogram --hist-*` (T806): Data Height, bins and the curve over the bars.

use argos_core::distribution_look::{DistributionCurve, HistHeight, HistScale};
use argos_core::graph::ScaleKind;
use std::path::{Path, PathBuf};
use std::process::Command;

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("argos-cli-hist-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn argos(args: &[&str]) -> (bool, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_argos")).args(args).output().expect("the program starts");
    (out.status.success(), String::from_utf8_lossy(&out.stderr).into_owned())
}

fn csv(dir: &Path) -> String {
    let path = dir.join("d.csv");
    let values = [2, 3, 3, 4, 5, 5, 6, 7, 8, 9, 11, 12, 14, 17, 19, 23, 31, 40, 58, 95];
    let text: String = values.iter().map(|v| format!("{v}\n")).collect();
    std::fs::write(&path, format!("A\n{text}")).unwrap();
    path.to_str().unwrap().to_string()
}

#[test]
fn a_histogram_takes_its_height_bins_scale_and_curve_and_keeps_them() {
    let dir = scratch("made");
    let data = csv(&dir);
    let (svg, saved) = (dir.join("o.svg"), dir.join("p.argos"));
    let (ok, e) = argos(&[
        "plot",
        &data,
        "-t",
        "histogram",
        "--y",
        "A",
        "--hist-height",
        "density",
        "--hist-scale",
        "log10",
        "--hist-bins",
        "4",
        "--hist-begin",
        "1",
        "--hist-end",
        "100",
        "--hist-curve",
        "laplace",
        "--hist-table",
        "--hist-fill",
        "-o",
        svg.to_str().unwrap(),
        "--save",
        saved.to_str().unwrap(),
    ]);
    assert!(ok, "{e}");
    let text = std::fs::read_to_string(&svg).unwrap();
    assert!(text.contains("Density"), "the Y axis title");
    assert!(text.contains("Laplace: Location mu = 18.6, Scale b = 16.2131"), "the table");
    let project = argos_io::project_file::load(&saved).unwrap();
    let layer = &project.graphs().next().unwrap().layers[0];
    let plot = &layer.plots[0];
    assert_eq!((plot.hist.height, plot.hist.scale, plot.hist.bins), (HistHeight::Density, HistScale::Log10, Some(4)));
    assert_eq!(layer.x_axis.scale, ScaleKind::Log10);
    let curve = plot.decor.distribution_curve.as_ref().unwrap();
    assert_eq!(curve.curve, DistributionCurve::Laplace);
    assert!(curve.show_table && curve.fill_to_base);
}

#[test]
fn every_curve_is_drawn_and_settings_that_cannot_work_say_why() {
    let dir = scratch("curves");
    let data = csv(&dir);
    let svg = dir.join("o.svg");
    let svg = svg.to_str().unwrap();
    let plot = |more: &[&str]| {
        let mut args = vec!["plot", data.as_str(), "-t", "histogram", "--y", "A", "-o", svg];
        args.extend_from_slice(more);
        argos(&args)
    };
    assert!(plot(&[]).0);
    let bare = std::fs::read_to_string(svg).unwrap();
    assert!(bare.contains("Count"));
    for curve in DistributionCurve::ALL {
        let (ok, e) = plot(&["--hist-curve", curve.name()]);
        assert!(ok, "{curve:?} {e}");
        assert_ne!(std::fs::read_to_string(svg).unwrap(), bare, "{curve:?} draws something");
    }
    for (args, says) in [
        (&["--hist-height", "percent"][..], "count, relative or density"),
        (&["--hist-bins", "0"], "between 1 and 10000"),
        (&["--hist-bin-size", "-1"], "above zero"),
        (&["--hist-bin-size", "1e-300"], "at most 10000 bins"),
        (&["--hist-begin", "nan"], "--hist-begin must be a finite number"),
        (&["--hist-begin", "inf"], "--hist-begin must be a finite number"),
        (&["--hist-end", "inf"], "--hist-end must be a finite number"),
        (&["--hist-scale", "log10", "--hist-begin", "0"], "above zero for bins on a logarithmic scale (Log10)"),
        (&["--hist-params", "1,2"], "need a --hist-curve"),
        (&["--hist-curve", "poisson", "--hist-params", "1,2"], "at most 1 value (lambda), but 2 were given"),
        (&["--hist-curve", "normal", "--hist-params", "1,2,3"], "at most 2 values (Mean and SD), but 3 were given"),
        (&["--hist-curve", "normal", "--hist-bandwidth", "1"], "for --hist-curve kernel"),
        (&["--hist-curve", "binomial", "--hist-params", "3"], "give at least 19 trials, or give p too"),
        (&["--hist-curve", "cauchy"], "lorentz"),
        // A negative value given as a word of its own reaches the program's check.
        (&["--hist-curve", "kernel", "--hist-extend", "-5"], "between 0 and 10000 percent"),
        (&["--hist-curve", "kernel", "--hist-bandwidth", "-1"], "a number above zero"),
        (&["--hist-bins", "-5"], "invalid value '-5'"),
    ] {
        let (ok, e) = plot(args);
        assert!(!ok && e.contains(says), "{args:?}: {e}");
    }
    // One value of a curve with two is enough: the other one is estimated.
    for args in [["normal", "3"], ["binomial", "19"]] {
        let (ok, e) = plot(&["--hist-curve", args[0], "--hist-params", args[1]]);
        assert!(ok, "{args:?}: {e}");
    }
    let (ok, e) = argos(&["plot", &data, "--y", "A", "--hist-height", "density", "-o", svg]);
    assert!(!ok && e.contains("need a graph with a histogram"), "{e}");
}

#[test]
fn a_column_without_numbers_is_refused_without_blaming_a_logarithmic_scale() {
    let dir = scratch("empty");
    let data = dir.join("m.csv");
    std::fs::write(&data, "A,B\n,1\nNA,2\n-,3\n").unwrap();
    let svg = dir.join("o.svg");
    let run = |more: &[&str]| {
        let mut args = vec!["plot", data.to_str().unwrap(), "-t", "histogram", "--y", "A", "-o", svg.to_str().unwrap()];
        args.extend_from_slice(more);
        argos(&args)
    };
    for more in [["--hist-scale", "linear"], ["--hist-curve", "normal"], ["--hist-height", "density"]] {
        let (ok, e) = run(&more);
        assert!(!ok && e.contains("has no numbers") && !e.contains("logarithmic"), "{more:?}: {e}");
    }
    let (ok, e) = run(&[]);
    assert!(!ok && e.contains("has no numbers") && !e.contains("logarithmic"), "no options: {e}");
}

#[test]
fn hide_bins_needs_a_curve_and_then_keeps_the_bars_out() {
    let dir = scratch("hide");
    let data = csv(&dir);
    let svg = dir.join("o.svg");
    let saved = dir.join("p.argos");
    let (ok, e) =
        argos(&["plot", &data, "-t", "histogram", "--y", "A", "--hist-hide-bins", "-o", svg.to_str().unwrap()]);
    assert!(!ok && e.contains("need a --hist-curve"), "{e}");
    let (ok, e) = argos(&[
        "plot",
        &data,
        "-t",
        "histogram",
        "--y",
        "A",
        "--hist-curve",
        "exponential",
        "--hist-hide-bins",
        "-o",
        svg.to_str().unwrap(),
        "--save",
        saved.to_str().unwrap(),
    ]);
    assert!(ok, "{e}");
    let project = argos_io::project_file::load(&saved).unwrap();
    let plot = &project.graphs().next().unwrap().layers[0].plots[0];
    assert!(plot.decor.distribution_curve.as_ref().unwrap().hide_bins);
    let (ok, e) = argos(&[
        "plot",
        &data,
        "-t",
        "histogram",
        "--y",
        "A",
        "--hist-curve",
        "exponential",
        "-o",
        svg.to_str().unwrap(),
    ]);
    assert!(ok, "{e}");
}
