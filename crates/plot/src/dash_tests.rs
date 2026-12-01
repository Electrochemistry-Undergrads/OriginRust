use super::*;
use crate::scene::{Cap, Item, Join, LayerScene, Scene, Stroke};
use sheaf_core::graph::{Dash, LineStyle};
use sheaf_core::template::Template;
use sheaf_core::{Color, ColumnData, Designation};

fn project(style: Dash, width: f64) -> (Project, WindowId) {
    let mut p = Project::new();
    let book = p.add_workbook("Data");
    let x = p.add_column(book, 0, Designation::X, ColumnData::numeric(vec![1.0, 2.0])).unwrap();
    let y = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![1.0, 1.0])).unwrap();
    let g = p.add_graph(Template::Line);
    p.add_plot_xy(g, 0, Some(x), y, None).unwrap();
    let line = &mut p.graph_mut(g).unwrap().layers[0].plots[0].line;
    line.dash = style;
    line.width_pt = width;
    line.color = Color::BLUE;
    (p, g)
}

fn data_stroke(p: &Project, g: WindowId) -> Stroke {
    layout::build_scene(p, g, &FixedMetrics).unwrap().layers[0]
        .plots
        .iter()
        .find_map(|item| match item {
            Item::Path { stroke: Some(s), .. } if s.color == Color::BLUE => Some(s.clone()),
            _ => None,
        })
        .expect("the verified two-point vector produces a line")
}

#[test]
fn thin_dash_data_lines_and_legend_samples_use_the_same_measured_pattern() {
    for style in Dash::ALL.into_iter().skip(1) {
        for width in [0.5, 1.0] {
            let (p, g) = project(style, width);
            let svg = render_svg_with(&p, g, &FixedMetrics).unwrap();
            let doc = roxmltree::Document::parse(&svg).unwrap();
            let strokes: Vec<_> = doc
                .descendants()
                .filter(|n| n.has_tag_name("path") && n.attribute("stroke") == Some("#0000FF"))
                .collect();
            assert_eq!(strokes.len(), 2, "data line and legend sample: {style:?}, {width}");
            assert_eq!(strokes[0].attribute("stroke-dasharray"), strokes[1].attribute("stroke-dasharray"));
            let s = data_stroke(&p, g);
            assert_eq!(s.width, width);
            assert_eq!(s.cap, Cap::Round);
            assert!(s.dash.iter().sum::<f64>() > style.pattern().iter().sum::<f64>() * width);
        }
    }
}

#[test]
fn thin_dash_raster_runs_match_origin_samples_at_both_resolutions() {
    // Visible on/off lengths, independently measured along verified blue horizontal
    // lines at 6400 px. Keep these at measurement precision rather than duplicating
    // the rounded interpolation table. A pixel at the lower resolution is 0.125 pt.
    let cases: &[(Dash, &[f64], &[f64])] = &[
        (Dash::Dash, &[3.243, 2.397], &[5.885, 4.315]),
        (Dash::Dot, &[1.323, 2.157], &[2.283, 3.837]),
        (Dash::DashDot, &[3.844, 0.958, 1.322, 1.077], &[6.837, 1.797, 2.288, 1.917]),
        (Dash::DashDotDot, &[3.001, 0.959, 1.323, 0.959, 1.322, 1.077], &[5.404, 1.794, 2.284, 1.798, 2.284, 1.914]),
        (Dash::ShortDash, &[1.803, 0.837], &[3.244, 1.436]),
        (Dash::ShortDot, &[0.963, 0.357], &[1.805, 0.475]),
        (Dash::ShortDashDot, &[2.641, 0.478, 0.963, 0.599], &[4.69, 0.84, 1.81, 0.95]),
    ];
    for &(style, half, one) in cases {
        for (width, measured) in [(0.5, half), (1.0, one)] {
            let (p, g) = project(style, width);
            let stroke = data_stroke(&p, g);
            let scene = Scene {
                width: 600.0,
                height: 12.0,
                background: Color::WHITE,
                layers: vec![LayerScene {
                    clip: Rect { x: 0.0, y: 0.0, w: 600.0, h: 12.0 },
                    grid: vec![],
                    plots: vec![Item::Path { d: "M0 6L600 6".into(), fill: None, stroke: Some(stroke) }],
                    overlay: vec![],
                    underlay_len: 0,
                    data_on_top: false,
                    objects: vec![],
                }],
            };
            for scale in [8.0, 16.0] {
                let r = render_scene_raster(&scene, scale).unwrap();
                let y = (6.0 * scale) as usize;
                let row = &r.rgba[y * r.width as usize * 4..(y + 1) * r.width as usize * 4];
                let mut runs = Vec::new();
                let mut was_ink = true;
                let mut len = 0;
                for pixel in row.as_chunks::<4>().0 {
                    let ink = pixel[0] < 128 && pixel[1] < 128 && pixel[2] > 200;
                    if ink != was_ink {
                        runs.push(len);
                        was_ink = ink;
                        len = 0;
                    }
                    len += 1;
                }
                // Exclude both edge periods, which can be truncated by clipping.
                for (i, &expected) in measured.iter().enumerate() {
                    let samples: Vec<_> = runs.iter().skip(i + measured.len()).step_by(measured.len()).collect();
                    assert!(samples.len() > 10);
                    let actual = samples[..samples.len() - 1].iter().map(|v| **v as f64).sum::<f64>()
                        / (samples.len() - 1) as f64
                        / scale;
                    assert!(
                        (actual - expected).abs() < 0.14,
                        "{style:?}, {width} pt, {scale} px/pt, component {i}: {actual} vs {expected}"
                    );
                }
            }
        }
    }
}

#[test]
fn thin_dash_interpolation_is_continuous_and_keeps_normal_width_periods() {
    for style in Dash::ALL {
        for width in [1.5, 2.0, 3.0, 5.0] {
            let line = LineStyle { dash: style, ..LineStyle::solid(Color::RED, width) };
            let s = plots::line_stroke(&line);
            let expected: Vec<_> = style.pattern().iter().map(|m| m * width).collect();
            assert_eq!(s.dash.len(), expected.len());
            for (actual, original) in s.dash.as_chunks::<2>().0.iter().zip(expected.as_chunks::<2>().0) {
                assert!((actual.iter().sum::<f64>() - original.iter().sum::<f64>()).abs() < 1e-12);
            }
            assert_eq!(s.width, width);
            assert_eq!(s.color, Color::RED);
            assert_eq!(s.join, Join::Round);
            assert_eq!(s.cap, Cap::Round);
        }
        for width in [0.5, 1.0, 1.5] {
            let before = dash::lengths(style, width - 1e-7);
            let after = dash::lengths(style, width + 1e-7);
            for (a, b) in before.iter().zip(after) {
                assert!((a - b).abs() < 1e-5);
                assert!(*a > 0.0);
            }
        }
        for width in [0.01, 0.25] {
            assert_eq!(
                dash::lengths(style, width),
                dash::lengths(style, 0.5).iter().map(|v| v * (width / 0.5)).collect::<Vec<_>>()
            );
        }
    }
}

#[test]
fn round_dash_caps_reach_both_data_and_legend_in_svg() {
    for style in Dash::ALL.into_iter().skip(1) {
        for width in [0.5, 1.0, 1.5, 3.0] {
            let (p, g) = project(style, width);
            let before = p.clone();
            let svg = render_svg_with(&p, g, &FixedMetrics).unwrap();
            let doc = roxmltree::Document::parse(&svg).unwrap();
            let strokes: Vec<_> = doc
                .descendants()
                .filter(|n| n.has_tag_name("path") && n.attribute("stroke") == Some("#0000FF"))
                .collect();
            assert_eq!(strokes.len(), 2, "data and legend: {style:?}, {width}");
            for stroke in &strokes {
                assert_eq!(stroke.attribute("stroke-linecap"), Some("round"), "{style:?}, {width}");
            }
            assert_eq!(strokes[0].attribute("stroke-dasharray"), strokes[1].attribute("stroke-dasharray"));
            assert_eq!(p, before, "rendering does not change the saved line style");
        }
    }
}

#[test]
fn round_dash_conversion_keeps_cartesian_grid_lengths_and_flat_caps() {
    let (mut p, g) = project(Dash::Dash, 0.5);
    p.graph_mut(g).unwrap().layers[0].x_axis.major_grid =
        Some(LineStyle { dash: Dash::Dash, ..LineStyle::solid(Color::RED, 0.5) });
    let svg = render_svg_with(&p, g, &FixedMetrics).unwrap();
    let doc = roxmltree::Document::parse(&svg).unwrap();
    let grid: Vec<_> = doc
        .descendants()
        .filter(|n| {
            n.has_tag_name("path")
                && n.attribute("stroke") == Some("#FF0000")
                && n.ancestors().any(|a| a.attribute("class") == Some("grid"))
        })
        .collect();
    assert!(!grid.is_empty());
    for stroke in grid {
        assert_eq!(stroke.attribute("stroke-linecap"), None, "grids keep their explicit flat-cap policy");
        assert_eq!(stroke.attribute("stroke-dasharray"), Some("3.24 2.4"), "flat caps need no shortening");
    }
}

fn round_dash_scene() -> Scene {
    let (p, g) = project(Dash::Dash, 4.0);
    Scene {
        width: 80.0,
        height: 16.0,
        background: Color::WHITE,
        layers: vec![LayerScene {
            clip: Rect { x: 0.0, y: 0.0, w: 80.0, h: 16.0 },
            grid: vec![],
            plots: vec![Item::Path { d: "M10 8L60 8".into(), fill: None, stroke: Some(data_stroke(&p, g)) }],
            overlay: vec![],
            underlay_len: 0,
            data_on_top: false,
            objects: vec![],
        }],
    }
}

fn raster_blue(image: &Raster, x: f64, y: f64) -> bool {
    let offset = ((y * 16.0) as usize * image.width as usize + (x * 16.0) as usize) * 4;
    image.rgba[offset] < 128 && image.rgba[offset + 1] < 128 && image.rgba[offset + 2] > 200
}

#[test]
fn round_dash_endpoints_render_as_discs_in_the_screen_raster() {
    let image = render_scene_raster(&round_dash_scene(), 16.0).unwrap();
    if let Some(folder) = std::env::var_os("SHEAF_ROUND_DASH_ARTIFACT_DIR") {
        let folder = std::path::PathBuf::from(folder);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("round-dash-caps.png"), raster::encode_png(&image, 1152.0).unwrap()).unwrap();
    }
    let blue = |x, y| raster_blue(&image, x, y);
    assert!(blue(9.0, 8.0), "a round cap extends beyond the first centreline point");
    assert!(!blue(8.2, 6.2), "the corner outside the cap's circle stays white");
    assert!(!blue(35.0, 8.0), "the gap remains open");
}

#[test]
fn round_dash_short_dots_remain_visible_and_separate_at_normal_widths() {
    let mut scene = round_dash_scene();
    let (p, g) = project(Dash::ShortDot, 3.0);
    scene.layers[0].plots[0] = Item::Path { d: "M10 8L70 8".into(), fill: None, stroke: Some(data_stroke(&p, g)) };
    let image = render_scene_raster(&scene, 16.0).unwrap();
    // The requested 0.95-width marks are smaller than a round dot. The dot's diameter
    // is three points; centres retain the measured six-point period.
    for centre in (16..=64).step_by(6) {
        assert!(raster_blue(&image, f64::from(centre), 8.0), "dot at {centre}");
        assert!(!raster_blue(&image, f64::from(centre) + 3.0, 8.0), "gap after {centre}");
    }
}

#[test]
fn round_dash_caps_reach_eps_and_emf_exports() {
    let scene = round_dash_scene();
    let eps = String::from_utf8(eps::write_eps(&scene, 1.0).bytes).unwrap();
    assert!(eps.contains("1 setlinecap"), "PostScript uses round caps for the dashed data stroke");
    let bytes = emf::write_emf(&scene, 1.0, &FixedMetrics);
    let word = |index: usize| u32::from_le_bytes(bytes[index..index + 4].try_into().unwrap());
    let mut offset = 0;
    let mut pens = 0;
    while offset + 8 <= bytes.len() {
        let kind = word(offset);
        let size = word(offset + 4) as usize;
        assert!(size >= 8 && offset + size <= bytes.len());
        if kind == 95 {
            // EMR_EXTCREATEPEN: the EXTLOGPEN pen style follows the five handle/bitmap words.
            let style = word(offset + 28);
            assert_eq!(style & 0xF, 7, "user-defined dash pattern");
            assert_eq!(style & 0xF00, 0, "PS_ENDCAP_ROUND");
            pens += 1;
        }
        offset += size;
    }
    assert_eq!(pens, 1, "the isolated scene contains only the dashed data pen");
}
