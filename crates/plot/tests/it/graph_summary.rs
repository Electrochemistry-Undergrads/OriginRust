//! The graphs of Graphical Summary's arrangements (T794) as they are drawn: texts measured with the fonts of the
//! machine, and names that look like a plot reference.

use argos_core::analysis::{GraphArrangement, GraphSummarySpec, Request, RowRange, Tool};
use argos_core::graph::Graph;
use argos_core::{ColumnData, Designation, Project};
use argos_plot::{SystemFonts, TextMeasurer};

const PAGE_IN: f64 = 11.0;

/// The graphs of two variables with these names by three groups.
fn graphs(vars: [&str; 2], group: &str, values: [&str; 3], arrangement: GraphArrangement) -> (Project, Vec<Graph>) {
    let mut p = Project::new();
    let book = p.add_workbook("names");
    let numbers = |scale: f64| (0..15).map(|i| scale * (1.0 + f64::from(i * i % 11))).collect();
    let texts = (0..15).map(|i| values[i % 3].to_string()).collect();
    let mut column = |name: &str, data| {
        let id = p.add_column(book, 0, Designation::Y, data).unwrap();
        p.column_mut(id).unwrap().long_name = name.into();
        id
    };
    let columns =
        vec![column(vars[0], ColumnData::numeric(numbers(1.0))), column(vars[1], ColumnData::numeric(numbers(3e-4)))];
    let groups = vec![column(group, ColumnData::text(texts))];
    let tool = Tool::GraphSummary(GraphSummarySpec { groups, level: 95.0, arrangement });
    let r = p.analyze(&Request { columns, rows: RowRange::All, tool }).unwrap();
    let ids: Vec<_> = r.new_graph.into_iter().chain(r.more_graphs).collect();
    let all = ids.iter().map(|w| p.graph(*w).unwrap().clone()).collect();
    (p, all)
}

const ARRANGEMENTS: [GraphArrangement; 3] =
    [GraphArrangement::PerVariable, GraphArrangement::PerGroup, GraphArrangement::AllInOne];

#[test]
fn chinese_names_and_capitals_stay_in_their_panels() {
    let cases = [
        (
            ["电极表面氧还原反应电流密度测量值在不同条件下的结果比较", "对电极漏电流密度测量值在不同条件下的结果比较"],
            "样品组别与生产线编号以及测量日期",
            [
                "第一条生产线夜班工人测量的样品组别甲乙丙丁戊己庚辛",
                "第二条生产线夜班工人测量的样品组别甲乙丙丁戊己庚辛",
                "第二条生产线白班工人测量的样品组别甲乙丙丁戊己庚辛",
            ],
        ),
        (
            ["MMMMMMMMMMWWWWWWWWWWMMMMMMMMMMWWWWWWWWWWMMMM", "TOTAL OXYGEN CONSUMPTION OF THE CONTROL ELECTRODE"],
            "MANUFACTURING SITE",
            ["WWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWW", "NORTHERN PLANT LINE NUMBER ONE", "NORTHERN PLANT LINE NUMBER TWO"],
        ),
    ];
    let m = SystemFonts::shared();
    for (vars, group, values) in cases {
        for arrangement in ARRANGEMENTS {
            for g in graphs(vars, group, values, arrangement).1 {
                let (table, panels) = g.layers.split_last().unwrap();
                for (k, layer) in panels.iter().enumerate() {
                    let room = layer.frame.width * PAGE_IN;
                    for l in &layer.labels {
                        let room = if l.font.size_pt >= 14.0 { 9.8 } else { room };
                        let wide = m.width(&l.text, &l.font, l.font.size_pt) / 72.0;
                        assert!(wide <= room, "layer {k}: {:?} is {wide:.2} in wide in {room:.2} in", l.text);
                    }
                    let font = &layer.x_axis.title_font;
                    let title = layer.x_axis.title.as_deref().unwrap_or("");
                    let wide = m.width(title, font, font.size_pt) / 72.0;
                    assert!(wide <= room, "layer {k}: the X title {title:?} is {wide:.2} in wide in {room:.2} in");
                }
                let label = table.labels.iter().find(|l| l.table).unwrap();
                let (cells, pt) = (label.cells(), label.font.size_pt);
                let wide: f64 = (0..cells[0].len())
                    .map(|c| {
                        let one = |r: &Vec<String>| m.width(&r[c], &label.font, pt);
                        (cells.iter().map(one).fold(2.5 * pt, f64::max) + 0.8 * pt) / 72.0
                    })
                    .sum();
                assert!(wide <= 9.8, "the table is {wide:.2} in wide");
            }
        }
    }
}

#[test]
fn a_name_that_looks_like_a_plot_reference_is_drawn_as_it_is() {
    for arrangement in ARRANGEMENTS {
        let (p, all) = graphs(["Yield %(1)", r"Loss \l(2)"], "%(2) site", ["%(1) a", "%(1) b", "c"], arrangement);
        let ids: Vec<_> = p.graphs().map(|g| g.id).collect();
        assert_eq!(ids.len(), all.len());
        let mut drawn = String::new();
        for id in ids {
            let svg = argos_plot::render_svg(&p, id).unwrap();
            let doc = roxmltree::Document::parse(&svg).unwrap();
            for t in doc.descendants().filter(|n| n.is_text()).filter_map(|n| n.text()) {
                drawn.push_str(t);
                drawn.push('\n');
            }
        }
        let labels: &[&str] = match arrangement {
            GraphArrangement::PerVariable => &["%(2) site=%(1) a", "Summary of Yield %(1)", r"Summary of Loss \l(2)"],
            GraphArrangement::PerGroup => &["Yield %(1)", r"Loss \l(2)", "Summary of %(2) site=%(1) a"],
            _ => &["Yield %(1) %(2) site=%(1) a", r"Loss \l(2) %(2) site=%(1) b"],
        };
        for want in labels {
            assert!(drawn.lines().any(|l| l == *want), "{arrangement:?}: no {want:?} in {drawn}");
        }
        // The X titles, and the names in the table.
        assert!(drawn.lines().filter(|l| *l == "Yield %(1)").count() >= 3, "{arrangement:?}: {drawn}");
        assert!(!drawn.contains("Histogram") && !drawn.contains("interval"), "a plot's name: {drawn}");
    }
}
