//! Gadgets > Quick Peaks (T140, graphing "Quick Peaks gadget"; measured against Origin 2016).

use super::*;
use crate::gadget::{GadgetKind, Integrator};

fn gauss(x: f64, c: f64, h: f64, s: f64) -> f64 {
    h * (-0.5 * ((x - c) / s).powi(2)).exp()
}

fn gadget(x0: f64, x1: f64) -> Integrator {
    Integrator {
        kind: GadgetKind::QuickPeaks,
        layer: 0,
        plot: 0,
        x0,
        x1,
        y0: 0.0,
        y1: 0.0,
        end_point_baseline: false,
        circle: false,
        absolute: false,
        snap: false,
        keep_graph: false,
        di: Default::default(),
        rise: Default::default(),
        hide_asymptotes: false,
    }
}

/// Origin's probe 1: `x = 0 to 20 step 0.1`, a sloping baseline and four peaks, the gadget over its
/// default range 2.80109 to 14.8011 (the plot's X axis ran from -2 to 22).
fn probe1() -> (Vec<f64>, Vec<f64>) {
    let x: Vec<f64> = (0..=200).map(|i| f64::from(i) * 0.1).collect();
    let y = x
        .iter()
        .map(|&x| {
            0.5 + 0.05 * x
                + gauss(x, 4.0, 10.0, 0.4)
                + gauss(x, 9.0, 6.0, 0.5)
                + gauss(x, 14.0, 3.0, 0.6)
                + gauss(x, 17.0, 0.5, 0.3)
        })
        .collect();
    (x, y)
}

#[test]
fn quick_peaks_matches_origin_on_three_peaks_and_a_sloping_baseline() {
    let (x, y) = probe1();
    let found = gadget(2.80109, 14.8011).quick_peaks(&x, &y).expect("rows in the range");
    // Origin: "3 peak(s) found" (the small peak at 17 lies outside the range), at rows 41, 91, 141.
    assert_eq!(found.first_row, 30, "rows 2.9 to 14.8 are inside the range");
    assert_eq!(found.peaks.len(), 3, "{found:?}");
    let rows: Vec<usize> = found.peaks.iter().map(|p| p.row).collect();
    assert_eq!(rows, [41, 91, 141]);
    // Origin's Result sheet: Peak X, Peak Y, Height, Area, FWHM. The baseline is Origin's (the three
    // heights agree to 1e-9); the area and width are taken within 3 %.
    let origin = [
        (4.0, 10.7, 9.9647590209, 9.9020819665, 0.9409166037),
        (9.0, 6.95, 5.9791851793, 7.3938970755, 1.1749852931),
        (14.0, 4.2, 2.0747437337, 2.2846052262, 1.1226036007),
    ];
    for (p, (px, py, h, a, w)) in found.peaks.iter().zip(origin) {
        assert!((p.x - px).abs() < 1e-9 && (p.y - py).abs() < 1e-9, "{p:?}");
        assert!((p.height - h).abs() < 0.03 * h, "height {} against {h}", p.height);
        assert!((p.area - a).abs() < 0.03 * a, "area {} against {a}", p.area);
        assert!((p.fwhm - w).abs() < 0.03 * w, "fwhm {} against {w}", p.fwhm);
    }
    for (p, (_, _, h, _, _)) in found.peaks.iter().zip(origin) {
        assert!((p.height - h).abs() < 1e-9, "height {} against {h}", p.height);
    }
}

#[test]
fn quick_peaks_filter_is_20_percent_of_the_largest_height_above_the_baseline() {
    // Origin's probe 2: a baseline of about 5 and peaks of height 10, 1.5, 2.5 and 4 at 4, 7, 10 and 13;
    // the peak of 1.5 (below 20 % of 10) is dropped although its Y is far above 20 % of the largest Y.
    let x: Vec<f64> = (0..=200).map(|i| f64::from(i) * 0.1).collect();
    let y: Vec<f64> = x
        .iter()
        .map(|&x| {
            5.0 + 0.05 * x
                + gauss(x, 4.0, 10.0, 0.4)
                + gauss(x, 7.0, 1.5, 0.4)
                + gauss(x, 10.0, 2.5, 0.4)
                + gauss(x, 13.0, 4.0, 0.4)
                + gauss(x, 17.0, 3.0, 0.4)
        })
        .collect();
    let found = gadget(2.80109, 14.8011).quick_peaks(&x, &y).unwrap();
    let at: Vec<f64> = found.peaks.iter().map(|p| p.x).collect();
    assert_eq!(at.len(), 3, "{at:?}");
    for (got, want) in at.iter().zip([4.0, 10.0, 13.0]) {
        assert!((got - want).abs() < 1e-9, "{at:?}");
    }
    // Origin: heights 9.9798, 2.4792, 3.9931 and FWHM 0.9419, 0.9377, 0.9421.
    for (p, (h, w)) in found.peaks.iter().zip([(9.9798, 0.9419), (2.4792, 0.9377), (3.9931, 0.9421)]) {
        assert!((p.height - h).abs() < 0.03 * h, "height {} against {h}", p.height);
        assert!((p.fwhm - w).abs() < 0.03 * w, "fwhm {} against {w}", p.fwhm);
    }
}

#[test]
fn quick_peaks_matches_origin_on_two_peaks_with_a_flat_baseline() {
    // Origin's probe 3: x = -50 to 50 step 0.5, peaks of 1 at -20 and 2 at 10 (sigma 3), range -44.9932 to
    // 30.0068. Origin: rows 61 and 121, Y 1 and 2, heights 0.99958 and 1.99862, areas 7.4774 and 14.9735,
    // FWHM 7.0643 and 7.0629.
    let x: Vec<f64> = (0..=200).map(|i| -50.0 + f64::from(i) * 0.5).collect();
    let y: Vec<f64> = x.iter().map(|&x| gauss(x, -20.0, 1.0, 3.0) + gauss(x, 10.0, 2.0, 3.0)).collect();
    let found = gadget(-44.9932, 30.0068).quick_peaks(&x, &y).unwrap();
    assert_eq!(found.peaks.len(), 2, "{found:?}");
    for (p, (row, px, py, h, a, w)) in found
        .peaks
        .iter()
        .zip([(61, -20.0, 1.0, 0.99958299, 7.4774459, 7.0643447), (121, 10.0, 2.0, 1.99862292, 14.9734547, 7.0629193)])
    {
        assert_eq!(p.row, row);
        assert!((p.x - px).abs() < 1e-9 && (p.y - py).abs() < 1e-9, "{p:?}");
        assert!((p.height - h).abs() < 0.01 * h, "height {} against {h}", p.height);
        assert!((p.area - a).abs() < 0.03 * a, "area {} against {a}", p.area);
        assert!((p.fwhm - w).abs() < 0.03 * w, "fwhm {} against {w}", p.fwhm);
    }
}

#[test]
fn quick_peaks_marks_the_peaks_inside_the_range() {
    let dir = std::env::temp_dir().join(format!("argos-app-ui-quick-peaks-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("peaks.csv");
    let mut text = String::from("x,y\n");
    for i in 0..=200 {
        let x = f64::from(i) * 0.1;
        text.push_str(&format!("{x},{}\n", gauss(x, 5.0, 10.0, 0.5) + gauss(x, 12.0, 6.0, 0.5)));
    }
    std::fs::write(&path, text).unwrap();
    let mut h = start(vec![path]);
    let ctx = h.ctx.clone();
    let graph = project(&h).graphs().next().unwrap().id;
    h.state_mut().apply(Action::StartQuickPeaks { graph }, &ctx);
    settle(&mut h);
    let mut g = h.state().graphs[&graph].gadget.expect("the gadget is open");
    assert_eq!(g.kind, GadgetKind::QuickPeaks);
    // Origin opens the gadget from 20 % to 70 % of the X axis.
    let geom = argos_plot::layout_geometry(project(&h), graph).unwrap().remove(0);
    assert!((g.x0 - geom.x.from_unit(0.2)).abs() < 1e-9 && (g.x1 - geom.x.from_unit(0.7)).abs() < 1e-9, "{g:?}");
    let (x, y) = crate::gadget::plot_xy(project(&h), graph, 0, 0).unwrap();
    (g.x0, g.x1) = (0.0, 20.0);
    let both = g.quick_peaks(&x, &y).unwrap().peaks;
    assert_eq!(both.len(), 2, "{both:?}");
    assert!((both[0].x - 5.0).abs() < 1e-9 && (both[1].x - 12.0).abs() < 1e-9);
    (g.x0, g.x1) = (8.0, 16.0);
    let one = g.quick_peaks(&x, &y).unwrap().peaks;
    assert_eq!(one.len(), 1, "only the peak inside the range: {one:?}");
    assert!((one[0].x - 12.0).abs() < 1e-9);

    // New Output appends the peaks of the range to the QkPeak workbook's Result sheet, one row each;
    // a second output goes below the first.
    (g.x0, g.x1) = (0.0, 20.0);
    h.state_mut().graphs.get_mut(&graph).unwrap().gadget = Some(g);
    for _ in 0..2 {
        h.state_mut().apply(Action::Gadget { graph, op: crate::gadget::GadgetOp::NewOutput }, &ctx);
        settle(&mut h);
    }
    assert_eq!(h.state().doc.undo_label(), Some("Quick Peaks"));
    let book = project(&h).workbooks().find(|b| b.long_name == crate::gadget::QUICK_PEAKS_BOOK).unwrap();
    let sheet = &book.sheets[0];
    assert_eq!(sheet.name, crate::gadget::QUICK_PEAKS_SHEET);
    let names: Vec<&str> = sheet.columns.iter().map(|c| c.long_name.as_str()).collect();
    assert_eq!(names, crate::gadget::QUICK_PEAKS_COLUMNS);
    assert_eq!(sheet.columns[1].text().unwrap(), ["Peak 1", "Peak 2", "Peak 1", "Peak 2"]);
    assert_eq!(sheet.columns[2].numeric().unwrap(), [51.0, 121.0, 51.0, 121.0]);
    assert_eq!(sheet.columns[3].numeric().unwrap(), [5.0, 12.0, 5.0, 12.0]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn quick_peaks_new_output_gives_the_worksheet_rows_after_a_data_range() {
    // T87: the data range leaves out the first five rows; the Peak Row written is still the worksheet row (51, 121).
    let dir = std::env::temp_dir().join(format!("argos-app-ui-quick-peaks-range-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("peaks.csv");
    let mut text = String::from("x,y\n");
    for i in 0..=200 {
        let x = f64::from(i) * 0.1;
        text.push_str(&format!("{x},{}\n", gauss(x, 5.0, 10.0, 0.5) + gauss(x, 12.0, 6.0, 0.5)));
    }
    std::fs::write(&path, text).unwrap();
    let mut h = start(vec![path]);
    let ctx = h.ctx.clone();
    let graph = project(&h).graphs().next().unwrap().id;
    let y = project(&h).graph(graph).unwrap().layers[0].plots[0].y;
    h.state_mut().doc.apply("Set As Begin", |p| {
        p.set_data_range_end(&[y], argos_core::data_range::RangeEnd::Begin, 5).unwrap();
    });
    let g = gadget(0.0, 20.0);
    h.state_mut().graphs.get_mut(&graph).unwrap().gadget = Some(g);
    h.state_mut().apply(Action::Gadget { graph, op: crate::gadget::GadgetOp::NewOutput }, &ctx);
    settle(&mut h);
    let book = project(&h).workbooks().find(|b| b.long_name == crate::gadget::QUICK_PEAKS_BOOK).unwrap();
    assert_eq!(book.sheets[0].columns[2].numeric().unwrap(), [51.0, 121.0]);
    let _ = std::fs::remove_dir_all(&dir);
}
