//! The title of a legend (T747).

use super::*;
use crate::scene::Item;
use argos_core::column::ColumnData;
use argos_core::template::Template;
use argos_core::{ColumnId, Designation};

fn graph(columns: u32) -> (Project, WindowId) {
    let mut p = Project::new();
    let book = p.add_workbook("Data");
    p.add_column(book, 0, Designation::X, ColumnData::numeric(vec![1.0, 2.0])).unwrap();
    let ids: Vec<ColumnId> = (0..4)
        .map(|i| p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![f64::from(i), 5.0])).unwrap())
        .collect();
    let g = p.plot_columns(Template::Line, &ids).unwrap();
    let l = &mut p.graph_mut(g).unwrap().layers[0].legend;
    (l.columns, l.frame, l.visible) = (columns, true, true);
    (p, g)
}

/// The box of the legend and its texts.
fn legend(p: &Project, g: WindowId) -> (Rect, Vec<(String, f64, f64)>) {
    let items = graph_scene(p, g).unwrap().layers.remove(0).overlay;
    let frame = items.iter().find_map(|i| match i {
        Item::Rect { rect, stroke: Some(_), .. } => Some(*rect),
        _ => None,
    });
    let frame = frame.unwrap();
    let inside = |x: f64, y: f64| x >= frame.x && x <= frame.x + frame.w && y >= frame.y && y <= frame.y + frame.h;
    let texts = items.iter().filter_map(|i| match i {
        Item::Text(t) if inside(t.x, t.y) => Some((t.text.clone(), t.x, t.y)),
        _ => None,
    });
    (frame, texts.collect())
}

#[test]
fn a_title_stands_above_all_columns_of_entries() {
    for columns in [1, 2] {
        let (mut p, g) = graph(columns);
        let (plain, entries) = legend(&p, g);
        let set = |p: &mut Project, t: &str| p.graph_mut(g).unwrap().layers[0].legend.title = Some(t.into());
        set(&mut p, "Run");
        let (frame, texts) = legend(&p, g);
        let row = 1.3 * p.graph(g).unwrap().layers[0].legend.font.size_pt;
        assert!((frame.h - plain.h - row).abs() < 1e-6 && (frame.w - plain.w).abs() < 1e-6);
        assert_eq!((texts.len(), texts[0].0.as_str()), (entries.len() + 1, "Run"));
        assert!(texts[1..].iter().all(|t| t.2 > texts[0].2 && t.1 > texts[0].1), "{texts:?}");
        // a long title makes the box wider, an empty one is no title
        set(&mut p, "A title that is much longer than the names of all of these plots");
        assert!(legend(&p, g).0.w > plain.w);
        set(&mut p, " ");
        assert_eq!(legend(&p, g).0, plain);
    }
}
