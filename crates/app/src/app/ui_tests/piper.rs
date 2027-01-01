//! Piper diagram with a sample name column (T389, graphing.md 39).

use super::*;

/// Sheet: A the sample names, B to G the six composition columns, H a second text column (notes).
fn piper_file(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("argos-app-ui-piper-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("sample.csv");
    let rows = "site,Ca,Mg,Na,Cl,SO4,HCO3,note\n\
                Well 1,3.1,1.0,0.5,1.0,3.0,2.0,a\n\
                Spring,1.2,0.5,0.2,1.0,1.0,1.0,b\n\
                River,0.8,4.2,0.6,2.0,1.0,2.0,c\n";
    std::fs::write(&path, rows).unwrap();
    path
}

fn composition(h: &Harness<'static, ArgosApp>) -> Vec<ColumnId> {
    ["B", "C", "D", "E", "F", "G"].iter().map(|s| column_id(h, s)).collect()
}

#[test]
fn a_piper_diagram_takes_one_text_column_of_names_in_one_undo_step() {
    let mut h = start(vec![piper_file("one")]);
    show_window(&mut h, "Book1 - sample.csv");
    let ctx = h.ctx.clone();
    let book = h.state().books.keys().next().copied().unwrap();
    let name = column_id(&h, "A");
    let mut columns = composition(&h);
    columns.push(name);
    let before = project(&h).graphs().count();
    h.state_mut().apply(Action::PlotColumns { book, columns, template: argos_core::template::Template::Piper }, &ctx);
    settle(&mut h);
    assert_eq!(project(&h).graphs().count(), before + 1, "one graph");
    let graph = project(&h).graphs().last().unwrap();
    assert_eq!(graph.layers[0].plots.len(), 1);
    assert_eq!(graph.layers[0].plots[0].decor.piper.unwrap().sample_id, Some(name));
    assert!(graph.layers[0].legend.visible, "the legend lists the names");
    h.state_mut().apply(Action::Undo, &ctx);
    settle(&mut h);
    assert_eq!(project(&h).graphs().count(), before, "one Undo removes the graph");
}

#[test]
fn two_text_columns_make_no_piper_diagram_and_a_warning() {
    let mut h = start(vec![piper_file("two")]);
    show_window(&mut h, "Book1 - sample.csv");
    let ctx = h.ctx.clone();
    let book = h.state().books.keys().next().copied().unwrap();
    let mut columns = composition(&h);
    columns.push(column_id(&h, "A"));
    columns.push(column_id(&h, "H"));
    let before = project(&h).graphs().count();
    h.state_mut().apply(Action::PlotColumns { book, columns, template: argos_core::template::Template::Piper }, &ctx);
    settle(&mut h);
    assert_eq!(project(&h).graphs().count(), before);
    assert!(h.state().status.contains("one text column"), "{}", h.state().status);
}

#[test]
fn deleting_the_name_column_takes_the_names_off_and_undo_brings_them_back() {
    let mut h = start(vec![piper_file("delete")]);
    show_window(&mut h, "Book1 - sample.csv");
    let ctx = h.ctx.clone();
    let book = h.state().books.keys().next().copied().unwrap();
    let name = column_id(&h, "A");
    let mut columns = composition(&h);
    columns.push(name);
    h.state_mut().apply(Action::PlotColumns { book, columns, template: argos_core::template::Template::Piper }, &ctx);
    settle(&mut h);
    let plot = |h: &Harness<'static, ArgosApp>| {
        let plot = &project(h).graphs().last().unwrap().layers[0].plots[0];
        (plot.decor.piper.unwrap().sample_id, plot.legend_lists_entries())
    };
    assert_eq!(plot(&h), (Some(name), true));
    h.state_mut().apply(Action::DeleteColumns(vec![name]), &ctx);
    settle(&mut h);
    assert_eq!(plot(&h), (None, false), "the ordinary legend, with a text to edit");
    h.state_mut().apply(Action::Undo, &ctx);
    settle(&mut h);
    assert_eq!(plot(&h), (Some(name), true));
}
