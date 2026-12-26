//! Timing scenarios for docs/perf/README.md. Not part of the build: copy it to `crates/app/src/app/ui_tests/speed.rs` and add
//! `mod speed;` to `crates/app/src/app/ui_tests.rs`. The scenarios measure, they do not check. Run one or all, in release:
//! `ARGOS_SPEED=edit_cell cargo test --release -p argos-app --bin argos-app -- --ignored --nocapture speed::scenarios`

use super::*;
use argos_core::{ColumnData, Designation};
use std::hint::black_box;
use std::time::Instant;

/// Smooth curves with a little repeatable noise, like measurements.
fn wave(rows: usize, c: usize) -> Vec<f64> {
    (0..rows)
        .map(|i| {
            let x = i as f64 / rows as f64 * 40.0;
            (x * (1.0 + c as f64 * 0.1)).sin() + 0.001 * ((i * 7919 + c * 104_729) % 1000) as f64
        })
        .collect()
}

fn book(p: &mut Project, rows: usize, columns: usize) -> (WindowId, Vec<ColumnId>) {
    let id = p.add_workbook("Data");
    // A new book can bring its own empty columns; the ones added here are what the scenarios use.
    let ids = (0..columns)
        .map(|c| {
            let (d, v) = if c == 0 {
                (Designation::X, (0..rows).map(|i| i as f64 * 0.01).collect())
            } else {
                (Designation::Y, wave(rows, c))
            };
            p.add_column(id, 0, d, ColumnData::numeric(v)).unwrap()
        })
        .collect();
    (id, ids)
}

fn with(p: Project, maximise: Option<WindowId>) -> Harness<'static, ArgosApp> {
    let mut h = start_auto_hide(Vec::new());
    h.state_mut().doc.replace(p);
    settle(&mut h);
    if let Some(id) = maximise {
        h.state_mut().workspace.activate(id);
        h.state_mut().workspace.toggle_maximise(id);
    } else {
        // A project with many windows opens only its first: show them all, side by side.
        let graphs: Vec<WindowId> = h.state().doc.project().graphs().map(|g| g.id).collect();
        for id in &graphs {
            h.state_mut().workspace.activate(*id);
        }
        h.state_mut().workspace.tile_horizontally();
        settle(&mut h);
        let drawn = h.state().graphs.values().filter(|g| g.page_and_content().is_some()).count();
        println!("SPEED   graphs in the project {}, on screen {drawn}", graphs.len());
    }
    settle(&mut h);
    h
}

/// Repeats `f` for the time in `ARGOS_SPEED_SECS` (default 2 s), at least three times, and prints the median.
fn measure(name: &str, mut f: impl FnMut()) {
    let budget: f64 = std::env::var("ARGOS_SPEED_SECS").ok().and_then(|s| s.parse().ok()).unwrap_or(2.0);
    let (begin, mut times) = (Instant::now(), Vec::new());
    while times.len() < 3 || begin.elapsed().as_secs_f64() < budget {
        let t = Instant::now();
        f();
        times.push(t.elapsed().as_secs_f64() * 1e3);
    }
    times.sort_by(f64::total_cmp);
    println!("SPEED {name:<28} median {:>10.3} ms  min {:>10.3} ms  n {}", times[times.len() / 2], times[0], times.len());
}

/// One frame, with the tessellation the real window does after it.
fn frame(h: &mut Harness<'static, ArgosApp>) {
    h.step();
    let shapes = h.output().shapes.clone();
    black_box(h.ctx.tessellate(shapes, h.ctx.pixels_per_point()));
}

/// Has every graph window draw its picture again, as Window > Refresh does.
fn bump(h: &mut Harness<'static, ArgosApp>) {
    h.state_mut().graphs.values_mut().for_each(|g| g.wait.redraw = true);
}

fn set_cell(h: &mut Harness<'static, ArgosApp>, column: ColumnId, v: f64) {
    h.state_mut().doc.apply("Edit cell", |p| {
        if let ColumnData::Numeric(d) = &mut p.column_mut(column).unwrap().data {
            std::sync::Arc::make_mut(d)[1] = v;
        }
    });
}

#[test]
#[ignore = "timing; run by hand"]
fn scenarios() {
    let wanted = std::env::var("ARGOS_SPEED").unwrap_or_default();
    let on = |name: &str| wanted.is_empty() || wanted == name;

    if on("frame_empty") {
        let mut h = with(Project::new(), None);
        measure("frame_empty", || frame(&mut h));
    }
    if on("frame_sheet") {
        let mut p = Project::new();
        let (id, _) = book(&mut p, 50_000, 10);
        let mut h = with(p, Some(id));
        measure("frame_sheet", || frame(&mut h));
    }
    if on("frame_wide_sheet") {
        let mut p = Project::new();
        let (id, _) = book(&mut p, 1_000, 500);
        let mut h = with(p, Some(id));
        measure("frame_wide_sheet", || frame(&mut h));
    }
    if on("frame_graph") {
        let mut p = Project::new();
        let (_, c) = book(&mut p, 50_000, 5);
        let g = p.plot_columns(Template::Line, &c[1..]).unwrap();
        let mut h = with(p, Some(g));
        measure("frame_graph", || frame(&mut h));
    }
    if on("frame_many_windows") {
        let mut p = Project::new();
        for _ in 0..12 {
            let (_, c) = book(&mut p, 500, 4);
            p.plot_columns(Template::Line, &c[1..]).unwrap();
        }
        let mut h = with(p, None);
        measure("frame_many_windows", || frame(&mut h));
    }
    for (name, template, rows, columns) in [
        ("redraw_line_1k", Template::Line, 1_000, 5),
        ("redraw_line_50k", Template::Line, 50_000, 5),
        ("redraw_line_500k", Template::Line, 500_000, 3),
        ("redraw_scatter_10k", Template::Scatter, 10_000, 5),
        ("redraw_scatter_100k", Template::Scatter, 100_000, 2),
    ] {
        if on(name) {
            let mut p = Project::new();
            let (_, c) = book(&mut p, rows, columns);
            let g = p.plot_columns(template, &c[1..]).unwrap();
            let mut h = with(p, Some(g));
            measure(name, || {
                bump(&mut h);
                frame(&mut h);
            });
        }
    }
    // Six small graphs on screen, one cell of an unrelated book changes.
    if on("edit_unrelated_graphs") {
        let mut p = Project::new();
        for _ in 0..6 {
            let (_, c) = book(&mut p, 2_000, 4);
            p.plot_columns(Template::Line, &c[1..]).unwrap();
        }
        let (_, other) = book(&mut p, 10, 2);
        let mut h = with(p, None);
        let mut v = 0.0;
        measure("edit_unrelated_graphs", || {
            v += 1.0;
            set_cell(&mut h, other[1], v);
            frame(&mut h);
        });
    }
    // The document alone: what one edit costs before anything is drawn.
    for (name, books, rows, columns) in
        [("edit_cell", 1, 50_000, 10), ("edit_cell_big_project", 40, 20_000, 30), ("edit_cell_long", 1, 1_000_000, 4)]
    {
        if on(name) {
            let mut p = Project::new();
            let mut last = Vec::new();
            for _ in 0..books {
                last = book(&mut p, rows, columns).1;
                p.plot_columns(Template::Line, &last[1..4]).unwrap();
            }
            let mut doc = Document::new(p);
            let mut v = 0.0;
            measure(name, || {
                v += 1.0;
                doc.apply("Edit cell", |p| {
                    if let ColumnData::Numeric(d) = &mut p.column_mut(last[1]).unwrap().data {
                        std::sync::Arc::make_mut(d)[1] = v;
                    }
                });
            });
        }
    }
    // A chain of ten Auto formula columns over 50 000 rows follows the edited cell.
    if on("edit_formula_chain") {
        let mut p = Project::new();
        let (_, c) = book(&mut p, 50_000, 12);
        for i in 2..12 {
            let from = argos_core::column::default_short_name(i - 1);
            let formula = format!("sin(col({from}))*2+col(A)");
            p.set_column_values_with(c[i], &formula, None, argos_core::column::RecalcMode::Auto).unwrap();
        }
        let mut doc = Document::new(p);
        let mut v = 0.0;
        measure("edit_formula_chain", || {
            v += 1.0;
            doc.apply("Edit cell", |p| {
                if let ColumnData::Numeric(d) = &mut p.column_mut(c[1]).unwrap().data {
                    std::sync::Arc::make_mut(d)[1] = v;
                }
            });
        });
    }
    for ext in ["svg", "png", "pdf", "emf"] {
        let name = format!("export_{ext}");
        if on(&name) {
            let mut p = Project::new();
            let (_, c) = book(&mut p, 50_000, 5);
            let g = p.plot_columns(Template::Line, &c[1..]).unwrap();
            measure(&name, || {
                black_box(argos_plot::export_bytes(&p, g, ext, 300.0, argos_plot::ExportSize::default()).unwrap());
            });
        }
    }
    for ext in ["argos", "opj"] {
        let mut p = Project::new();
        let mut c = Vec::new();
        for _ in 0..6 {
            c = book(&mut p, 50_000, 10).1;
        }
        p.plot_columns(Template::Line, &c[1..4]).unwrap();
        let path = std::env::temp_dir().join(format!("argos-speed-{}.{ext}", std::process::id()));
        let (save, load) = (format!("save_{ext}"), format!("load_{ext}"));
        if on(&save) || on(&load) {
            argos_io::save::save_project(&p, &path).unwrap();
        }
        if on(&save) {
            measure(&save, || {
                argos_io::save::save_project(&p, &path).unwrap();
            });
        }
        if on(&load) {
            measure(&load, || {
                black_box(argos_io::open_project(&path).unwrap());
            });
        }
    }
}
