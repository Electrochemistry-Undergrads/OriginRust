//! `argos plot -t violin` (T37): one kernel density silhouette per Y column.

use argos_core::graph::PlotKind;
use std::path::PathBuf;
use std::process::Command;

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("argos-cli-violin-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn argos(args: &[&str]) -> (bool, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_argos")).args(args).output().expect("the program starts");
    (out.status.success(), String::from_utf8_lossy(&out.stderr).into_owned())
}

fn csv(dir: &std::path::Path) -> PathBuf {
    let path = dir.join("d.csv");
    let mut text = String::from("x,alpha,beta,gamma\n");
    for i in 0..24 {
        let (a, b, c) =
            (5.0 + (i % 7) as f64 * 0.5, 2.0 + (i * i % 11) as f64 * 0.4, 8.0 + (i % 5) as f64 + (i / 12) as f64 * 6.0);
        text.push_str(&format!("{},{a},{b},{c}\n", i + 1));
    }
    std::fs::write(&path, text).unwrap();
    path
}

#[test]
fn every_violin_template_draws_one_silhouette_per_y_column() {
    for (template, kind) in [
        ("violin", PlotKind::Violin),
        ("violin-box", PlotKind::ViolinBox),
        ("violin-point", PlotKind::ViolinPoint),
        ("violin-quartile", PlotKind::ViolinQuartile),
        ("violin-stick", PlotKind::ViolinStick),
        ("half-violin", PlotKind::HalfViolin),
    ] {
        let dir = scratch(template);
        let csv = csv(&dir);
        let (svg, saved) = (dir.join("o.svg"), dir.join("p.argos"));
        let (ok, e) = argos(&[
            "plot",
            csv.to_str().unwrap(),
            "-t",
            template,
            "-o",
            svg.to_str().unwrap(),
            "--save",
            saved.to_str().unwrap(),
        ]);
        assert!(ok, "{template}: {e}");
        let text = std::fs::read_to_string(&svg).unwrap();
        assert!(text.contains("<svg") && text.contains("alpha") && text.contains("gamma"), "{template}");
        // One silhouette per Y column: a closed path with a point for each side of every grid point.
        let silhouettes = text
            .split("<path ")
            .filter(|p| {
                let d = p.split("d=\"").nth(1).and_then(|r| r.split('"').next()).unwrap_or("");
                d.matches('L').count() + 1 >= 200 && d.ends_with('Z')
            })
            .count();
        // Each silhouette is a fill and an outline.
        assert_eq!(silhouettes, 2 * 3, "{template}: a fill and an outline for each of three columns");
        let project = argos_io::project_file::load(&saved).unwrap();
        let layer = &project.graphs().next().unwrap().layers[0];
        assert_eq!(layer.plots.len(), 3, "{template}");
        assert!(layer.plots.iter().all(|p| p.kind == kind), "{template}");
        assert_eq!(layer.default_kind, kind);
    }
}

#[test]
fn the_png_export_works_and_a_right_y_axis_is_refused() {
    let dir = scratch("png");
    let csv = csv(&dir);
    let png = dir.join("o.png");
    let (ok, e) = argos(&["plot", csv.to_str().unwrap(), "-t", "violin", "-o", png.to_str().unwrap()]);
    assert!(ok, "{e}");
    assert!(std::fs::metadata(&png).unwrap().len() > 1000);
    let svg = dir.join("o.svg");
    let (ok, e) = argos(&[
        "plot",
        csv.to_str().unwrap(),
        "-t",
        "violin",
        "--y",
        "alpha",
        "--y2",
        "beta",
        "-o",
        svg.to_str().unwrap(),
    ]);
    assert!(!ok);
    assert!(e.contains("violin plot cannot have a right Y axis"), "{e}");
}

/// Runs `argos plot` on `csv` with `extra` options, saving the project; returns the project or the error text.
fn plot_saved(dir: &std::path::Path, csv: &std::path::Path, extra: &[&str]) -> Result<argos_core::Project, String> {
    let (saved, svg) = (dir.join("p.argos"), dir.join("o.svg"));
    let mut args = vec!["plot", csv.to_str().unwrap()];
    args.extend_from_slice(extra);
    args.extend_from_slice(&["-o", svg.to_str().unwrap(), "--save", saved.to_str().unwrap()]);
    let (ok, e) = argos(&args);
    if !ok {
        return Err(e);
    }
    Ok(argos_io::project_file::load(&saved).unwrap())
}

#[test]
fn the_distribution_settings_of_a_violin_are_saved_for_every_violin() {
    let dir = scratch("distribution");
    let csv = csv(&dir);
    let project = plot_saved(
        &dir,
        &csv,
        &[
            "-t",
            "violin",
            "-y",
            "alpha",
            "-y",
            "beta",
            "--violin-bandwidth",
            "silverman",
            "--violin-extend",
            "300",
            "--violin-scale",
            "area",
            "--violin-scale-max",
            "150",
        ],
    )
    .unwrap();
    let layer = &project.graphs().next().unwrap().layers[0];
    assert_eq!(layer.plots.len(), 2);
    for plot in &layer.plots {
        let v = &plot.decor.violin;
        assert_eq!(v.bandwidth, argos_core::graph_style::RidgeBandwidth::Silverman);
        assert_eq!(v.extend_pct, 300.0);
        assert_eq!(v.scale, argos_core::violin_style::ViolinScale::Area);
        assert_eq!(v.scale_max_pct, 150.0);
        assert!(v.split_by.is_none());
    }
}

#[test]
fn a_split_violin_takes_a_two_level_column_last_and_the_violin_options_check_their_values() {
    let dir = scratch("split");
    let path = dir.join("s.csv");
    let mut text = String::from("alpha,beta,side\n");
    for i in 0..30 {
        let side = if i % 2 == 0 { "left" } else { "right" };
        text.push_str(&format!("{},{},{side}\n", 5.0 + (i % 7) as f64 * 0.5, 2.0 + (i * i % 11) as f64 * 0.4));
    }
    std::fs::write(&path, text).unwrap();
    let project = plot_saved(&dir, &path, &["-t", "split-violin", "-y", "alpha", "-y", "beta", "-y", "side"])
        .unwrap_or_else(|e| panic!("split violin: {e}"));
    let layer = &project.graphs().next().unwrap().layers[0];
    assert_eq!(layer.plots.len(), 2, "one violin for every column but the last");
    assert!(layer.plots.iter().all(|p| p.decor.violin.split_by.is_some()), "the split column is kept");

    // A split column with many values is refused; so are the options without a violin, or with a bad value.
    let err = plot_saved(&dir, &csv(&dir), &["-t", "violin", "-y", "alpha", "--violin-split", "alpha"]).unwrap_err();
    assert!(err.contains("--violin-split"), "{err}");
    assert!(err.contains("three or more levels"), "the count stops at three: {err}");
    let err = plot_saved(&dir, &path, &["-t", "violin", "-y", "alpha", "--violin-extend", "-5"]).unwrap_err();
    assert!(err.contains("--violin-extend"), "{err}");
    let err = plot_saved(&dir, &path, &["-t", "violin", "-y", "alpha", "--violin-scale", "height"]).unwrap_err();
    assert!(err.contains("--violin-scale"), "{err}");
    let err = plot_saved(&dir, &path, &["-t", "violin", "-y", "alpha", "--violin-scale-within"]).unwrap_err();
    assert!(err.contains("--violin-split"), "{err}");
    let err = plot_saved(&dir, &path, &["-t", "box", "-y", "alpha", "--violin-scale", "area"]).unwrap_err();
    assert!(err.contains("violin"), "{err}");
}

#[test]
fn a_split_violin_template_takes_scale_within_without_the_split_option() {
    let dir = scratch("split-scale-within");
    let path = dir.join("s.csv");
    let mut text = String::from("alpha,beta,side\n");
    for i in 0..30 {
        let side = if i % 2 == 0 { "left" } else { "right" };
        text.push_str(&format!("{},{},{side}\n", 5.0 + (i % 7) as f64 * 0.5, 2.0 + (i * i % 11) as f64 * 0.4));
    }
    std::fs::write(&path, text).unwrap();
    // The template already names the split column, so --violin-scale-within needs no --violin-split.
    let project = plot_saved(
        &dir,
        &path,
        &[
            "-t",
            "split-violin",
            "-y",
            "alpha",
            "-y",
            "beta",
            "-y",
            "side",
            "--violin-scale-within",
            "--violin-scale",
            "area",
        ],
    )
    .unwrap_or_else(|e| panic!("split violin with scale within: {e}"));
    let layer = &project.graphs().next().unwrap().layers[0];
    assert!(layer.plots.iter().all(|p| p.decor.violin.scale_within_plot && p.decor.violin.split_by.is_some()));
}

#[test]
fn a_half_violin_refuses_the_split_and_scale_within_options() {
    let dir = scratch("half-split");
    let path = dir.join("s.csv");
    let mut text = String::from("alpha,beta,side\n");
    for i in 0..30 {
        let side = if i % 2 == 0 { "left" } else { "right" };
        text.push_str(&format!("{},{},{side}\n", 5.0 + (i % 7) as f64 * 0.5, 2.0 + (i * i % 11) as f64 * 0.4));
    }
    std::fs::write(&path, text).unwrap();
    let err = plot_saved(&dir, &path, &["-t", "half-violin", "-y", "alpha", "--violin-split", "side"]).unwrap_err();
    assert!(err.contains("two-sided violin"), "{err}");
    let err = plot_saved(&dir, &path, &["-t", "half-violin", "-y", "alpha", "--violin-scale-within"]).unwrap_err();
    assert!(err.contains("two-sided violin"), "{err}");
}
