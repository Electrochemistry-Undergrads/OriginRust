//! Gadgets > FFT (T142, graphing "FFT gadget", measured against Origin 2026-12-08).

use super::*;
use crate::gadget::{FftView, GadgetKind, fft_plot};

/// 400 points at X = 0, 0.25 ... 99.75 of `0.5 + 2 sin(2 pi 0.5 x) + sin(2 pi 1.2 x)`, the data Origin's gadget was
/// measured on.
fn open_wave(name: &str) -> (Harness<'static, ArgosApp>, WindowId, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("argos-app-ui-fft-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("wave.csv");
    let mut text = String::from("t,v\n");
    for i in 0..400 {
        let t = f64::from(i) * 0.25;
        let w = std::f64::consts::PI * 2.0;
        text.push_str(&format!("{t},{}\n", 0.5 + 2.0 * (w * 0.5 * t).sin() + (w * 1.2 * t).sin()));
    }
    std::fs::write(&path, text).unwrap();
    let mut h = start(vec![path]);
    let ctx = h.ctx.clone();
    let graph = project(&h).graphs().next().unwrap().id;
    h.state_mut().apply(Action::StartFft { graph }, &ctx);
    settle(&mut h);
    (h, graph, dir)
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-9 * b.abs().max(1e-3)
}

#[test]
fn the_fft_gadget_opens_over_x_0_to_10_and_uses_the_rows_strictly_inside() {
    let (h, graph, dir) = open_wave("default");
    let g = h.state().graphs[&graph].gadget.expect("the gadget is open");
    assert_eq!(g.kind, GadgetKind::Fft);
    assert_eq!((g.x0, g.x1), (0.0, 10.0), "Origin's FFT Preferences: X From 0, To 10, whatever the axis");
    let (x, y) = crate::gadget::plot_xy(project(&h), graph, 0, 0).unwrap();
    let (f, a) = g.spectrum(&x, &y).unwrap();
    // Origin: x = 0.25 ... 9.75 (0 and 10 are not used) = 39 points, 20 rows, frequency step 1 / (39 * 0.25).
    assert_eq!(f.len(), 20);
    assert!(close(f[1], 1.0 / 9.75), "{}", f[1]);
    // Origin's amplitudes of those rows (the DC row, then 0.5128 Hz and 1.2308 Hz as the peaks).
    for (row, want) in [
        (0, 0.499_999_999_999_996_2),
        (1, 0.023_874_159_655_441_27),
        (2, 0.054_407_706_885_304_43),
        (5, 1.957_418_195_570_15),
        (6, 0.216_555_768_031_084_6),
        (12, 0.936_684_552_195_518_5),
        (19, 0.056_694_375_523_409_51),
    ] {
        assert!((a[row] - want).abs() < 1e-9, "row {row}: {} against Origin's {want}", a[row]);
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn expand_to_full_range_takes_every_row_with_four_percent_to_spare() {
    let (mut h, graph, dir) = open_wave("expand");
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Gadget { graph, op: crate::gadget::GadgetOp::ExpandRange }, &ctx);
    settle(&mut h);
    let g = h.state().graphs[&graph].gadget.unwrap();
    // Origin measured -3.99179 to 103.752 for data 0 to 99.75.
    assert!((g.x0 + 3.99).abs() < 1e-9 && (g.x1 - 103.74).abs() < 1e-9, "{} {}", g.x0, g.x1);
    let (x, y) = crate::gadget::plot_xy(project(&h), graph, 0, 0).unwrap();
    let (f, a) = g.spectrum(&x, &y).unwrap();
    assert_eq!(f.len(), 201, "400 points, 201 rows as Origin's sheet");
    assert!(close(f[1], 0.01));
    assert!((a[0] - 0.5).abs() < 1e-9);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn too_few_rows_give_no_spectrum() {
    let (mut h, graph, dir) = open_wave("few");
    let mut g = h.state().graphs[&graph].gadget.unwrap();
    let (x, y) = crate::gadget::plot_xy(project(&h), graph, 0, 0).unwrap();
    (g.x0, g.x1) = (0.1, 0.2);
    assert!(g.spectrum(&x, &y).is_none(), "no row inside");
    h.state_mut().graphs.get_mut(&graph).unwrap().gadget = Some(g);
    settle(&mut h);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_preview_plots_amplitude_against_frequency_on_origins_scales() {
    // Origin's first probe: 999 rows at 0.01 of 3 sin(2 pi 5 x) + 1.5 sin(2 pi 12 x) + 0.5; the preview's Y axis ran
    // 6E-05 to 7 for amplitudes 1.4E-4 to 3.0 on a log scale, X 0 to 56 for frequencies to 50.
    let f: Vec<f64> = (0..500).map(|k| f64::from(k) / 9.99).collect();
    let mut a = vec![0.000_143; 500];
    a[0] = 0.5;
    a[50] = 2.9877;
    let p = fft_plot(&f, &a, FftView::default()).unwrap();
    assert!((p.y_axis.0 - 6.0e-5).abs() < 0.2e-5 && (p.y_axis.1 - 7.0).abs() < 0.1, "{:?}", p.y_axis);
    assert!((p.x_axis.1 - 55.0).abs() < 1.0, "{:?}", p.x_axis);
    // Without Keep DC Offset the zero frequency's amplitude is 0 (Origin's sheet, measured), and the linear axis
    // runs from 0 to twice the largest amplitude rounded up (1.957 gave 4).
    let lin = fft_plot(&f, &a, FftView { keep_dc: false, log: false, ..FftView::default() }).unwrap();
    assert_eq!(lin.y[0], 0.0);
    assert_eq!(lin.y_axis, (0.0, 6.0));
}

#[test]
fn a_range_of_two_or_three_rows_still_gives_origins_spectrum() {
    let (h, graph, dir) = open_wave("small");
    let g = h.state().graphs[&graph].gadget.unwrap();
    let w = std::f64::consts::PI * 2.0;
    let wave = |x: f64| 0.5 + 2.0 * (w * 0.05 * x).sin() + (w * 0.12 * x).sin();
    // Origin, data at 0, 2.5, 5 ... and the range 0 to 10: the rows 2.5, 5 and 7.5 gave two rows, DC 2.0346377
    // and 0.4484228 at 0.1333 Hz; at 0, 3.4, 6.8 ...: the rows 3.4 and 6.8 gave 2.0362112 and 0.7627965 at 0.1471.
    let x: Vec<f64> = (0..=40).map(|i| f64::from(i) * 2.5).collect();
    let y: Vec<f64> = x.iter().map(|v| wave(*v)).collect();
    let (f, a) = g.spectrum(&x, &y).unwrap();
    assert_eq!(f.len(), 2);
    assert!(close(f[1], 1.0 / 7.5) && close(a[0], 2.034_637_712_152_131_5) && close(a[1], 0.448_422_804_153_634_6));
    let x: Vec<f64> = (0..=40).map(|i| f64::from(i) * 3.4).collect();
    let y: Vec<f64> = x.iter().map(|v| wave(*v)).collect();
    let (f, a) = g.spectrum(&x, &y).unwrap();
    assert_eq!(f.len(), 2);
    assert!(close(f[1], 1.0 / 6.8) && close(a[0], 2.036_211_192_602_553_2) && close(a[1], 0.762_796_514_219_440_8));
    let _ = std::fs::remove_dir_all(&dir);
}
