//! T80: a requested layer colour scale uses the existing saved graph object.

use argos_core::layer_scale::{LayerScale, LayerScaleKind};
use argos_core::template::Template;
use argos_core::{ColumnData, ColumnId, Designation, Project};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{SystemTime, UNIX_EPOCH};

fn scratch(tag: &str) -> PathBuf {
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    let dir = std::env::temp_dir().join(format!("argos-cli-color-scale-{tag}-{}-{stamp}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn csv(dir: &Path) -> PathBuf {
    let path = dir.join("mapped.csv");
    std::fs::write(&path, "X,Signal,Intensity\ns,A,counts\n0,2,10\n1,4,30\n2,3,20\n").unwrap();
    path
}

fn project_with_data() -> (Project, ColumnId, ColumnId) {
    let mut p = Project::new();
    let book = p.add_workbook("Signals");
    p.add_column(book, 0, Designation::X, ColumnData::numeric(vec![0.0, 1.0, 2.0])).unwrap();
    let y = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![2.0, 4.0, 3.0])).unwrap();
    let z = p.add_column(book, 0, Designation::Z, ColumnData::numeric(vec![10.0, 30.0, 20.0])).unwrap();
    p.column_mut(z).unwrap().long_name = "Intensity".into();
    (p, y, z)
}

fn mapped_input(dir: &Path) -> PathBuf {
    let path = dir.join("input.argos");
    argos_io::project_file::save(&project_with_data().0, &path).unwrap();
    path
}

fn plot(input: &Path, options: &[&str], output: &Path, save: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_argos"))
        .arg("plot")
        .arg(input)
        .args(options)
        .arg("-o")
        .arg(output)
        .arg("--save")
        .arg(save)
        .output()
        .expect("the CLI starts")
}

fn succeeds(result: Output) {
    assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stderr));
}

#[test]
fn without_the_flag_mapped_templates_keep_their_existing_scale_default() {
    let dir = scratch("default");
    let save = dir.join("plain.argos");
    succeeds(plot(&mapped_input(&dir), &["-t", "color-mapped"], &dir.join("plain.svg"), &save));
    let project = argos_io::project_file::load(&save).unwrap();
    let graph = project.graphs().next().unwrap();
    assert!(LayerScale::applies(&graph.layers[0], LayerScaleKind::Color));
    assert!(graph.layers[0].scales.is_empty());
}

#[test]
fn color_scale_flag_adds_a_saved_scale_and_renders_its_mapped_column() {
    let dir = scratch("mapped");
    let svg = dir.join("mapped.svg");
    let save = dir.join("mapped.argos");
    succeeds(plot(&mapped_input(&dir), &["-t", "color-mapped", "--color-scale", "--no-legend"], &svg, &save));
    let project = argos_io::project_file::load(&save).unwrap();
    let graph = project.graphs().next().unwrap();
    assert_eq!(graph.layers[0].scales, vec![LayerScale::new(LayerScaleKind::Color)]);
    assert!(!graph.layers[0].legend.visible);
    let svg = std::fs::read_to_string(svg).unwrap();
    // Origin 2016's colour scale (T80): no title by default, labels at the eight level bounds over Z 10..30.
    assert!(!svg.contains("Intensity"), "no default title");
    assert!(svg.contains(">10.00</text>") && svg.contains(">30.00</text>"), "the scale spans the source Z values");
    assert!(svg.contains(">12.50</text>"), "eight equal levels");
}

fn project_with_layers() -> Project {
    let (mut p, y, z) = project_with_data();
    let id = p.add_graph(Template::Scatter);
    p.add_plot(id, 0, y).unwrap();
    let graph = p.graph_mut(id).unwrap();
    graph.layers[0].plots[0].color_from = Some(z);
    let mut existing = graph.layers[0].clone();
    existing.plots[0].size_from = Some(z);
    let mut color = LayerScale::new(LayerScaleKind::Color);
    color.title = Some("Keep this title".into());
    color.position = Some((0.85, 0.15));
    existing.scales = vec![LayerScale::new(LayerScaleKind::Bubble), color];
    let mut unmapped = graph.layers[0].clone();
    unmapped.plots[0].color_from = None;
    let mut hidden = graph.layers[0].clone();
    hidden.plots[0].visible = false;
    graph.layers.extend([existing, unmapped, hidden]);
    p
}

#[test]
fn color_scale_flag_preserves_existing_scales_and_skips_ineligible_layers() {
    let dir = scratch("layers");
    let input = dir.join("input.argos");
    let source = project_with_layers();
    let graph_name = source.graphs().next().unwrap().name.clone();
    argos_io::project_file::save(&source, &input).unwrap();
    let control = dir.join("control.argos");
    succeeds(plot(&input, &["--graph", &graph_name], &dir.join("control.svg"), &control));
    let mut expected = argos_io::project_file::load(&control).unwrap();
    let id = expected.graphs().next().unwrap().id;
    expected.graph_mut(id).unwrap().layers[0].scales.push(LayerScale::new(LayerScaleKind::Color));
    let save = dir.join("scaled.argos");
    succeeds(plot(&input, &["--graph", &graph_name, "--color-scale"], &dir.join("scaled.svg"), &save));
    let actual = argos_io::project_file::load(&save).unwrap();
    assert_eq!(actual, expected, "only the missing eligible layer scale changes");
    let again = dir.join("again.argos");
    succeeds(plot(&save, &["--graph", &graph_name, "--color-scale"], &dir.join("again.svg"), &again));
    assert_eq!(argos_io::project_file::load(&again).unwrap(), actual, "repeated requests do not duplicate scales");
}

#[test]
fn color_scale_flag_rejects_an_unmapped_graph_without_writing_outputs() {
    let dir = scratch("unmapped");
    let output = dir.join("invalid.svg");
    let save = dir.join("invalid.argos");
    let result = plot(&csv(&dir), &["-t", "line", "--color-scale"], &output, &save);
    assert!(!result.status.success());
    let error = String::from_utf8_lossy(&result.stderr);
    assert!(error.contains("--color-scale") && error.contains("colour-mapped"), "{error}");
    assert!(!output.exists() && !save.exists());
}

#[test]
fn color_scale_flag_scales_a_colour_map_surface_by_its_z_column() {
    let dir = scratch("surface");
    // A 3 x 3 grid with Z = X * Y, plotted as a Color Map Surface (T166).
    let mut p = Project::new();
    let book = p.add_workbook("grid");
    let (mut xs, mut ys, mut zs) = (Vec::new(), Vec::new(), Vec::new());
    for i in 0..3 {
        for j in 0..3 {
            xs.push(i as f64);
            ys.push(j as f64);
            zs.push((i * j) as f64);
        }
    }
    p.add_column(book, 0, Designation::X, ColumnData::numeric(xs)).unwrap();
    let y = p.add_column(book, 0, Designation::Y, ColumnData::numeric(ys)).unwrap();
    p.add_column(book, 0, Designation::Z, ColumnData::numeric(zs)).unwrap();
    let id = p.plot_columns(Template::ColorMapSurface3d, &[y]).unwrap();
    let name = p.graph(id).unwrap().name.clone();
    let input = dir.join("surface.argos");
    argos_io::project_file::save(&p, &input).unwrap();
    let save = dir.join("scaled.argos");
    succeeds(plot(&input, &["--graph", &name, "--color-scale"], &dir.join("scaled.svg"), &save));
    let project = argos_io::project_file::load(&save).unwrap();
    let graph = project.graphs().next().unwrap();
    assert_eq!(graph.layers[0].scales, vec![LayerScale::new(LayerScaleKind::Color)]);
}
