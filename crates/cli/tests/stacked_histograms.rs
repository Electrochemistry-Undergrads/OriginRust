//! `argos plot -t stacked-histograms` (T62): independent bottom-first histogram panels.

use argos_core::graph::PlotKind;
use std::path::{Path, PathBuf};
use std::process::Command;

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("argos-cli-stackhist-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn argos(args: &[&str]) -> (bool, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_argos")).args(args).output().expect("the program starts");
    (out.status.success(), String::from_utf8_lossy(&out.stderr).into_owned())
}

fn csv(dir: &Path, columns: usize) -> PathBuf {
    let path = dir.join("d.csv");
    let mut text = String::from("x,alpha,beta,gamma\n");
    for i in 0..30 {
        let row: Vec<String> =
            (0..columns).map(|c| format!("{}", 5.0 + c as f64 * 6.0 + ((i * (c + 3)) % 11) as f64 * 0.9)).collect();
        text.push_str(&format!("{},{}\n", i + 1, row.join(",")));
    }
    let header = ["x", "alpha", "beta", "gamma"][..columns + 1].join(",");
    let body: Vec<&str> = text.lines().skip(1).collect();
    std::fs::write(&path, format!("{header}\n{}\n", body.join("\n"))).unwrap();
    path
}

fn s(p: &Path) -> &str {
    p.to_str().unwrap()
}

#[test]
fn three_columns_become_independent_bottom_first_histogram_panels() {
    let dir = scratch("three");
    let data = csv(&dir, 3);
    let (png, saved) = (dir.join("o.png"), dir.join("p.argos"));
    let (ok, e) = argos(&["plot", s(&data), "-t", "stacked-histograms", "-o", s(&png), "--save", s(&saved)]);
    assert!(ok, "{e}");
    assert!(std::fs::metadata(&png).unwrap().len() > 1000);
    let project = argos_io::project_file::load(&saved).unwrap();
    let g = project.graphs().next().unwrap();
    assert_eq!(g.layers.len(), 3);
    assert!(g.layers.iter().all(|l| l.plots[0].kind == PlotKind::Histogram));
    assert!(g.layers.iter().all(|l| l.link.is_none() && l.plots[0].hist.bin_size.is_some()));
    assert!(g.layers.iter().all(|l| l.x_axis.show_tick_labels));
    assert!(g.page_frame(0).top > g.page_frame(1).top && g.page_frame(1).top > g.page_frame(2).top);
    assert!(g.page.width_pt < g.page.height_pt);
    for layer in &g.layers {
        assert!(layer.x_axis.show_opposite && layer.y_axis.show_opposite);
        assert!(!layer.x_axis.opposite_ticks && !layer.y_axis.opposite_ticks);
        assert_eq!(layer.legend.position, argos_core::graph::LegendPosition::Automatic);
        assert_eq!(layer.legend.background, Some(argos_core::Color::WHITE));
        assert_eq!(layer.plots[0].line.color, argos_core::Color::RED);
        assert_eq!(layer.plots[0].symbol.color, argos_core::Color::WHITE);
        assert_eq!(layer.plots[0].decor.fill.pattern, argos_core::graph_style::FillPattern::BackwardDiagonal);
    }
}

#[test]
fn stacked_histograms_refuse_panels_and_text_only_data() {
    let dir = scratch("bad");
    let data = csv(&dir, 3);
    let out = dir.join("bad.svg");
    let (ok, e) = argos(&["plot", s(&data), "-t", "stacked-histograms", "--panels", "stack", "-o", s(&out)]);
    assert!(!ok && e.contains("--panels"), "{e}");
    let text = dir.join("t.csv");
    std::fs::write(&text, "a,b\nx,y\nz,w\n").unwrap();
    let (ok, _) = argos(&["plot", s(&text), "-t", "stacked-histograms", "-o", s(&out)]);
    assert!(!ok);
    assert!(!out.exists());
}
