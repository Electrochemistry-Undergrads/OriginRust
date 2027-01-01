//! T776: the box charts by season of a decomposition survive a save and an open of the project file: the box plot
//! keeps its column of seasons, and the seasons read 1 to 4 again.

use argos_core::analysis::{DecomposeSpec, Request, RowRange, Tool};
use argos_core::graph::PlotKind;
use argos_core::{ColumnData, Designation, Project};
use argos_io::{open_project, save::save_project};

#[test]
fn the_box_charts_by_season_keep_their_seasons_after_a_save_and_an_open() {
    let mut p = Project::new();
    let book = p.add_workbook("seasons");
    let pattern = [1.2, 0.8, 1.05, 0.95];
    let y: Vec<f64> = (0..18).map(|i| (3.0 + 0.5 * f64::from(i)) * pattern[i as usize % 4]).collect();
    let yc = p.add_column(book, 0, Designation::Y, ColumnData::numeric(y)).unwrap();
    let spec = DecomposeSpec { period: 4, horizon: 0, ..Default::default() };
    p.analyze(&Request { columns: vec![yc], rows: RowRange::All, tool: Tool::Decompose(spec) }).unwrap();

    // The box charts: the plots of kind Box, each with the column of seasons it is grouped by.
    let groups_of = |p: &Project| -> Vec<(String, Vec<f64>)> {
        p.graphs()
            .flat_map(|gr| gr.layers.iter().flat_map(|l| l.plots.iter()))
            .filter(|plot| plot.kind == PlotKind::Box)
            .map(|plot| {
                let group = plot.indexed.as_ref().expect("grouped by season").group;
                let column = p.column(group).unwrap();
                (column.long_name.clone(), column.numeric().unwrap().to_vec())
            })
            .collect()
    };
    let before = groups_of(&p);
    assert_eq!(before.len(), 2, "one box chart for the detrended data and one for the residuals");

    let folder = std::env::temp_dir().join(format!("argos-season-boxes-save-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join("seasons.argos");
    let saved = save_project(&p, &path).unwrap();
    assert!(saved.main_written && saved.refusal.is_none());
    let opened = open_project(&path).unwrap();
    assert_eq!(groups_of(&opened.project), before);
    let seasons: Vec<f64> = (0..18).map(|i| (i % 4 + 1) as f64).collect();
    assert!(before.iter().all(|(name, values)| name == "Season of row" && *values == seasons));
    std::fs::remove_file(&path).unwrap();
    std::fs::remove_dir(folder).unwrap();
}
