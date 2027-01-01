//! T776: the box charts by season of a decomposition, as they are drawn: one box per season under the two panels
//! of the detrended data and the residuals, with the seasons 1 to 4 as their X tick labels.

use argos_core::analysis::{DecomposeSpec, Request, RowRange, Tool};
use argos_core::{ColumnData, Designation, Project};

#[test]
fn the_box_charts_by_season_are_drawn_with_the_seasons_as_tick_labels() {
    let mut p = Project::new();
    let book = p.add_workbook("seasons");
    let pattern = [1.2, 0.8, 1.05, 0.95];
    let y: Vec<f64> =
        (0..18).map(|i| (3.0 + 0.5 * f64::from(i)) * pattern[i as usize % 4] + f64::from(i % 3)).collect();
    let yc = p.add_column(book, 0, Designation::Y, ColumnData::numeric(y)).unwrap();
    let spec = DecomposeSpec { period: 4, horizon: 0, ..Default::default() };
    let tool = Tool::Decompose(spec);
    let r = p.analyze(&Request { columns: vec![yc], rows: RowRange::All, tool }).unwrap();
    let seasonal = r.more_graphs[1];
    let svg = argos_plot::render_svg(&p, seasonal).unwrap();
    let doc = roxmltree::Document::parse(&svg).unwrap();
    let texts: Vec<String> =
        doc.descendants().filter(|n| n.is_text()).filter_map(|n| n.text()).map(|t| t.trim().to_string()).collect();
    // Two bar panels and two box panels, each with the tick labels 1 to 4 under it.
    for season in ["1", "2", "3", "4"] {
        let count = texts.iter().filter(|t| t.as_str() == season).count();
        assert!(count >= 4, "season {season} appears {count} times, expected under each of the four panels");
    }
}
