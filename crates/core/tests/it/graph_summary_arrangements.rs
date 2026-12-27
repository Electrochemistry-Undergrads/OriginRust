//! T794: Graphical Summary's arrangements Per Variable, Per Group and All in One through `Project::analyze`. The
//! data are made for this test (two variables, three groups of unequal size, one with four numbers and one with
//! ten). The expected numbers come from numpy and scipy (`np.std(ddof=1)`, `scipy.stats.t.ppf`,
//! `scipy.stats.chi2.ppf`, `scipy.stats.anderson(x, 'norm').statistic` for the unadjusted A-squared), and the
//! P-value from the formula of D'Agostino and Stephens written out in python; none comes from this code.

use argos_core::analysis::{GraphArrangement, GraphSummarySpec, Request, ResultTable, RowRange, Tool};
use argos_core::{ColumnData, ColumnId, Designation, Project, WindowId};

/// Rows of the sheet: the groups a, b, c in turn for the first variable (Height) and the second (Mass).
const HEIGHT: [f64; 21] = [
    12.1, 14.3, 11.8, 13.0, 15.2, 12.7, 13.9, 10.4, 9.8, 11.1, 10.9, 16.0, 15.2, 14.8, 17.1, 15.9, 16.4, 14.1, 15.5,
    16.8, 13.7,
];
const MASS: [f64; 21] =
    [3.1, 2.8, 3.5, 3.0, 2.9, 3.3, 3.2, 4.4, 4.1, 3.9, 4.6, 5.2, 5.0, 4.8, 5.6, 5.1, 4.9, 5.4, 5.3, 4.7, 5.0];
const GROUP: [&str; 21] =
    ["a", "a", "a", "a", "a", "a", "a", "b", "b", "b", "b", "c", "c", "c", "c", "c", "c", "c", "c", "c", "c"];

fn project() -> (Project, WindowId, Vec<ColumnId>, ColumnId) {
    let mut p = Project::new();
    let book = p.add_workbook("summary");
    let h = p.add_column(book, 0, Designation::Y, ColumnData::numeric(HEIGHT.to_vec())).unwrap();
    p.column_mut(h).unwrap().long_name = "Height".into();
    let m = p.add_column(book, 0, Designation::Y, ColumnData::numeric(MASS.to_vec())).unwrap();
    p.column_mut(m).unwrap().long_name = "Mass".into();
    let g =
        p.add_column(book, 0, Designation::Y, ColumnData::text(GROUP.iter().map(|s| s.to_string()).collect())).unwrap();
    p.column_mut(g).unwrap().long_name = "Lot".into();
    (p, book, vec![h, m], g)
}

fn run(p: &mut Project, vars: &[ColumnId], groups: Vec<ColumnId>, arrangement: GraphArrangement) -> ResultTable {
    let spec = GraphSummarySpec { groups, level: 95.0, arrangement };
    let r = p.analyze(&Request { columns: vars.to_vec(), rows: RowRange::All, tool: Tool::GraphSummary(spec) });
    r.unwrap().table.expect("the summary table")
}

/// The expected rows: (title, [N, Mean, Mean upper, Mean lower, SD, SD upper, SD lower, Minimum, Median, Maximum,
/// A-Squared, P-Value]); NaN where the test needs eight numbers.
fn expected() -> Vec<(&'static str, [f64; 12])> {
    let nan = f64::NAN;
    vec![
        (
            "Height a",
            [
                7.0,
                13.285_714_285_7,
                14.425_226_050_5,
                12.146_202_520_9,
                1.232_110_075_5,
                2.713_187_844_5,
                0.793_963_610_5,
                11.8,
                13.0,
                15.2,
                nan,
                nan,
            ],
        ),
        (
            "Height b",
            [
                4.0,
                10.55,
                11.473_275_154_5,
                9.626_724_845_5,
                0.580_229_839_5,
                2.163_414_387_5,
                0.328_694_138_7,
                9.8,
                10.65,
                11.1,
                nan,
                nan,
            ],
        ),
        (
            "Height c",
            [
                10.0,
                15.55,
                16.348_904_181_5,
                14.751_095_818_5,
                1.116_791_037_9,
                2.038_825_090_4,
                0.768_168_194_4,
                13.7,
                15.7,
                17.1,
                0.157_168_166_692_116_53,
                0.929_129_849_607_5,
            ],
        ),
        (
            "Mass a",
            [
                7.0,
                3.114_285_714_3,
                3.337_200_857_5,
                2.891_370_571,
                0.241_029_537_8,
                0.530_762_977_4,
                0.155_317_845_3,
                2.8,
                3.1,
                3.5,
                nan,
                nan,
            ],
        ),
        (
            "Mass b",
            [
                4.0,
                4.25,
                4.744_731_383_4,
                3.755_268_616_6,
                0.310_912_635_1,
                1.159_252_458_6,
                0.176_128_757_7,
                3.9,
                4.25,
                4.6,
                nan,
                nan,
            ],
        ),
        (
            "Mass c",
            [
                10.0,
                5.1,
                5.299_503_509_3,
                4.900_496_490_7,
                0.278_886_675_5,
                0.509_138_354_6,
                0.191_828_074_1,
                4.7,
                5.05,
                5.6,
                0.140_202_018_166_868_6,
                0.958_019_881_3,
            ],
        ),
    ]
}

fn assert_table(t: &ResultTable) {
    assert_eq!(
        t.headers,
        [
            "N",
            "Mean",
            "Mean upper",
            "Mean lower",
            "SD",
            "SD upper",
            "SD lower",
            "Minimum",
            "Median",
            "Maximum",
            "A-Squared",
            "P-Value"
        ]
    );
    let want = expected();
    let names: Vec<&str> = t.rows.iter().map(|r| r.0.as_str()).collect();
    let want_names: Vec<&str> = want.iter().map(|w| w.0).collect();
    assert_eq!(names, want_names, "rows and their order");
    for ((name, got), (_, exp)) in t.rows.iter().zip(&want) {
        for (i, (g, e)) in got.iter().zip(exp).enumerate() {
            if e.is_nan() {
                assert!(g.is_nan(), "{name}: {} should be empty, is {g}", t.headers[i]);
            } else {
                let tol = 1e-8 * e.abs().max(1.0);
                assert!((g - e).abs() <= tol, "{name}: {} is {g}, expected {e}", t.headers[i]);
            }
        }
        // Origin's order: the upper limit before the lower one.
        assert!(got[2] > got[3] && got[5] > got[6], "{name}: the upper limit comes before the lower");
    }
}

#[test]
fn per_variable_table_has_origin_columns_and_order() {
    let (mut p, _book, vars, g) = project();
    let t = run(&mut p, &vars, vec![g], GraphArrangement::PerVariable);
    assert_table(&t);
}

#[test]
fn per_group_table_has_the_same_rows_for_the_same_data() {
    let (mut p, _book, vars, g) = project();
    let t = run(&mut p, &vars, vec![g], GraphArrangement::PerGroup);
    assert_table(&t);
}

#[test]
fn all_in_one_table_has_the_same_rows_for_the_same_data() {
    let (mut p, _book, vars, g) = project();
    let t = run(&mut p, &vars, vec![g], GraphArrangement::AllInOne);
    assert_table(&t);
}

#[test]
fn without_a_group_column_each_variable_is_one_row() {
    let (mut p, _book, vars, _g) = project();
    let t = run(&mut p, &vars, Vec::new(), GraphArrangement::AllInOne);
    let names: Vec<&str> = t.rows.iter().map(|r| r.0.as_str()).collect();
    assert_eq!(names, ["Height", "Mass"]);
    assert_eq!(t.rows[0].1[0], 21.0);
}

// ----- the graphs of the arrangements -------------------------------------------------------------------------

use argos_core::graph::{Graph, PlotKind, ScaleLink, TextLabel};

fn graphs_of(r: &argos_core::analysis::Report) -> Vec<WindowId> {
    r.new_graph.into_iter().chain(r.more_graphs.iter().copied()).collect()
}

fn run_graphs(
    p: &mut Project,
    vars: &[ColumnId],
    groups: Vec<ColumnId>,
    arrangement: GraphArrangement,
) -> (argos_core::analysis::Report, Vec<WindowId>) {
    let spec = GraphSummarySpec { groups, level: 95.0, arrangement };
    let r =
        p.analyze(&Request { columns: vars.to_vec(), rows: RowRange::All, tool: Tool::GraphSummary(spec) }).unwrap();
    let g = graphs_of(&r);
    (r, g)
}

/// The X and Y values of plot `j` of layer `k` (sheet columns).
fn xy(p: &Project, gr: &Graph, k: usize, j: usize) -> (Vec<f64>, Vec<f64>) {
    let plot = &gr.layers[k].plots[j];
    let x = plot.x.map(|id| p.column(id).unwrap().numeric().unwrap().to_vec()).unwrap_or_default();
    let y = p.column(plot.y).unwrap().numeric().unwrap().to_vec();
    (x, y)
}

/// The table under the panels: the cells of the table label of the last layer.
fn table_of(gr: &Graph) -> Vec<Vec<String>> {
    let last = gr.layers.last().unwrap();
    let t: &TextLabel = last.labels.iter().find(|l| l.table).expect("a table under the panels");
    t.cells()
}

/// Panels (three layers per band) and the table layer: every frame inside the page, no two panels overlap, and
/// the table lies below every panel.
fn assert_fits(gr: &Graph) {
    let n = gr.layers.len();
    // A linked panel must keep its own frame: the renderer takes the frame from the parent when the link's units are
    // "% of Linked Layer", which would put every row of a column on the first row's place.
    for i in 0..n - 1 {
        assert!(gr.frame_parent(i).is_none(), "layer {i} takes its frame from its parent");
    }
    let panels: Vec<_> = gr.layers[..n - 1].iter().map(|l| l.frame).collect();
    for f in &panels {
        assert!(
            f.left >= 0.0 && f.top >= 0.0 && f.left + f.width <= 1.0 && f.top + f.height <= 1.0,
            "{f:?} leaves the page"
        );
    }
    for (i, a) in panels.iter().enumerate() {
        for b in &panels[i + 1..] {
            let apart = a.left + a.width <= b.left + 1e-9
                || b.left + b.width <= a.left + 1e-9
                || a.top + a.height <= b.top + 1e-9
                || b.top + b.height <= a.top + 1e-9;
            assert!(apart, "panels overlap: {a:?} and {b:?}");
        }
    }
    let table = gr.layers[n - 1].frame;
    let lowest = panels.iter().map(|f| f.top + f.height).fold(0.0, f64::max);
    assert!(table.top >= lowest, "the table starts above the panels");
    assert!(table.top + table.height <= 1.0 + 1e-9, "the table frame leaves the page");
}

#[test]
fn per_variable_draws_a_row_per_group_and_links_each_column_to_its_first_panel() {
    let (mut p, _book, vars, g) = project();
    let (r, graphs) = run_graphs(&mut p, &vars, vec![g], GraphArrangement::PerVariable);
    assert_eq!(graphs.len(), 2, "one graph per variable");
    let names: Vec<String> = graphs.iter().map(|w| p.graph(*w).unwrap().long_name.clone()).collect();
    assert_eq!(names, ["Height", "Mass"]);
    let gr = p.graph(graphs[0]).unwrap();
    // 3 groups: nine panel layers and the table's layer.
    assert_eq!(gr.layers.len(), 10);
    assert_fits(gr);
    let labels: Vec<&str> = (0..3).map(|b| gr.layers[3 * b].labels[0].text.as_str()).collect();
    assert_eq!(labels, ["Lot=a", "Lot=b", "Lot=c"], "band labels name the groups, in order");
    for band in 0..3 {
        assert_eq!(gr.layers[3 * band].plots.len(), 2, "histogram and normal curve");
        assert_eq!(gr.layers[3 * band + 1].plots.len(), 5, "box, median, two whiskers and the mean mark");
        assert_eq!(gr.layers[3 * band + 2].plots.len(), 4, "mean and median intervals and the two estimates");
        assert_eq!(gr.layers[3 * band].plots[0].kind, PlotKind::Column);
        for col in 0..3 {
            let layer = &gr.layers[3 * band + col];
            if band == 0 {
                assert!(layer.link.is_none(), "the first panel of a column is not linked");
            } else {
                let link = layer.link.as_ref().expect("a panel below the first one is linked");
                assert_eq!((link.parent, link.x.clone()), (col, ScaleLink::Straight), "the X scale of the column");
            }
        }
    }
    // The table: Origin's columns and the groups in order, under the panels.
    let cells = table_of(gr);
    assert_eq!(
        cells[0],
        ["Lot", "N", "Mean", "95% UCI", "95% LCI", "SD", "95% UCI", "95% LCI", "Min", "Median", "Max", "AD", "P"]
    );
    let rows: Vec<&str> = cells[1..].iter().map(|c| c[0].as_str()).collect();
    assert_eq!(rows, ["a", "b", "c"]);
    assert_eq!(cells[1][1], "7", "N of group a");
    assert_eq!(cells[2][1], "4", "N of group b");
    assert_eq!(cells[3][1], "10", "N of group c");
    // The report table says the same rows and their order for every arrangement.
    assert_eq!(r.table.unwrap().rows.len(), 6);
}

#[test]
fn per_group_draws_one_graph_per_group_with_a_row_per_variable() {
    let (mut p, _book, vars, g) = project();
    let (_r, graphs) = run_graphs(&mut p, &vars, vec![g], GraphArrangement::PerGroup);
    assert_eq!(graphs.len(), 3, "one graph per group");
    let names: Vec<String> = graphs.iter().map(|w| p.graph(*w).unwrap().long_name.clone()).collect();
    assert_eq!(names, ["Lot=a", "Lot=b", "Lot=c"]);
    for w in &graphs {
        let gr = p.graph(*w).unwrap();
        assert_eq!(gr.layers.len(), 7, "two variables, three layers each, and the table");
        assert_fits(gr);
        let labels: Vec<&str> = (0..2).map(|b| gr.layers[3 * b].labels[0].text.as_str()).collect();
        assert_eq!(labels, ["Height", "Mass"]);
        // Different variables have different units: no panel of this graph shares an X scale with another.
        for layer in &gr.layers[..gr.layers.len() - 1] {
            assert!(layer.link.is_none(), "a panel of another variable is linked");
        }
        let cells = table_of(gr);
        assert_eq!(cells[0][0], "Variable");
        assert_eq!(cells.len(), 3);
    }
}

#[test]
fn all_in_one_draws_every_variable_group_in_one_graph() {
    let (mut p, _book, vars, g) = project();
    let (_r, graphs) = run_graphs(&mut p, &vars, vec![g], GraphArrangement::AllInOne);
    assert_eq!(graphs.len(), 1, "one graph");
    let gr = p.graph(graphs[0]).unwrap();
    assert_eq!(gr.layers.len(), 19, "six subsets, three layers each, and the table");
    assert_fits(gr);
    let labels: Vec<&str> = (0..6).map(|b| gr.layers[3 * b].labels[0].text.as_str()).collect();
    assert_eq!(labels, ["Height Lot=a", "Height Lot=b", "Height Lot=c", "Mass Lot=a", "Mass Lot=b", "Mass Lot=c"]);
    // The X scale is linked within a column and within a variable: the rows of Height follow the first Height row,
    // the rows of Mass the first Mass row.
    for band in 0..6 {
        let root = if band < 3 { 0 } else { 3 };
        for col in 0..3 {
            let link = gr.layers[3 * band + col].link.as_ref();
            if band == root {
                assert!(link.is_none(), "band {band} is the first of its variable");
            } else {
                let link = link.expect("a row of the same variable is linked");
                assert_eq!(
                    (link.parent, link.x.clone()),
                    (3 * root + col, ScaleLink::Straight),
                    "band {band} column {col}"
                );
            }
        }
    }
    let cells = table_of(gr);
    let rows: Vec<&str> = cells[1..].iter().map(|c| c[0].as_str()).collect();
    assert_eq!(rows, labels);
    assert_eq!(cells[0][0], "Subset");
}

#[test]
fn the_box_chart_and_the_intervals_hold_the_numbers_of_their_group() {
    let (mut p, _book, vars, g) = project();
    let (_r, graphs) = run_graphs(&mut p, &vars, vec![g], GraphArrangement::PerVariable);
    let gr = p.graph(graphs[0]).unwrap();
    // Height a: seven numbers 11.8 .. 15.2; Origin's quartile rule gives Q1 12.1, median 13.0, Q3 14.3; no outliers.
    let (x, y) = xy(&p, gr, 1, 0);
    assert_eq!(x, [12.1, 14.3, 14.3, 12.1, 12.1]);
    assert_eq!(y, [0.7, 0.7, 1.3, 1.3, 0.7]);
    assert_eq!(xy(&p, gr, 1, 1).0, [13.0, 13.0]);
    assert_eq!(xy(&p, gr, 1, 2).0, [11.8, 12.1], "lower whisker to the smallest number");
    assert_eq!(xy(&p, gr, 1, 3).0, [14.3, 15.2], "upper whisker to the largest number");
    let (mean_x, _) = xy(&p, gr, 1, 4);
    assert!((mean_x[0] - 13.285_714_285_7).abs() < 1e-9, "the mean mark");
    // The intervals: Student t for the mean (scipy t.ppf(0.975, 6)); the median interval of seven numbers is
    // [x(1), x(7)] (scipy binom.cdf(0, 7, 0.5) = 0.0078 <= 0.025 < binom.cdf(1, 7, 0.5) = 0.0625).
    let (mx, _) = xy(&p, gr, 2, 0);
    assert!((mx[0] - 12.146_202_520_9).abs() < 1e-8 && (mx[1] - 14.425_226_050_5).abs() < 1e-8, "{mx:?}");
    assert_eq!(xy(&p, gr, 2, 1).0, [11.8, 15.2]);
    // Height c (ten numbers): Q1 14.8, Q3 16.4 (Origin's rule), mean 15.55, median 15.7.
    // Height c is the third band: its box chart is layer 7 and its intervals layer 8.
    let (x, _) = xy(&p, gr, 7, 0);
    assert_eq!(x, [14.8, 16.4, 16.4, 14.8, 14.8]);
    let (est, _) = xy(&p, gr, 8, 2);
    assert_eq!(est, [15.55]);
    // The estimates are named.
    assert_eq!(gr.layers[8].plots[2].label.as_deref(), Some("Mean"));
    assert_eq!(gr.layers[8].plots[3].label.as_deref(), Some("Median"));
}

#[test]
fn an_extreme_number_is_an_outlier_beyond_one_and_a_half_quartile_ranges() {
    // n = 9: Q1 = 2 (h = 2.25, the third number), Q3 = 4 (h = 6.75, the seventh), IQR 2; the fences are -1 and 7.
    let mut p = Project::new();
    let book = p.add_workbook("out");
    let y = p
        .add_column(book, 0, Designation::Y, ColumnData::numeric(vec![1.0, 2.0, 2.0, 3.0, 3.0, 3.0, 4.0, 4.0, 30.0]))
        .unwrap();
    let (_r, graphs) = run_graphs(&mut p, &[y], Vec::new(), GraphArrangement::AllInOne);
    let gr = p.graph(graphs[0]).unwrap();
    // The outliers plot is the box chart's fifth plot (after the outline, the median and the two whiskers).
    let plots = &gr.layers[1].plots;
    let outliers = plots.iter().position(|pl| pl.label.as_deref() == Some("Outliers")).expect("an outliers plot");
    assert_eq!(xy(&p, gr, 1, outliers).0, [30.0]);
    let (lo, _) = xy(&p, gr, 1, 2);
    let (hi, _) = xy(&p, gr, 1, 3);
    assert_eq!((lo[0], hi[1]), (1.0, 4.0), "whiskers to 1 and 4");
    assert_eq!(xy(&p, gr, 1, 1).0, [3.0, 3.0], "median 3");
}

fn project_with(y: Vec<f64>, g: Option<Vec<&str>>) -> (Project, Vec<ColumnId>, Option<ColumnId>) {
    let mut p = Project::new();
    let book = p.add_workbook("edge");
    let yid = p.add_column(book, 0, Designation::Y, ColumnData::numeric(y)).unwrap();
    p.column_mut(yid).unwrap().long_name = "V".into();
    let gid = g.map(|g| {
        let id =
            p.add_column(book, 0, Designation::Y, ColumnData::text(g.into_iter().map(String::from).collect())).unwrap();
        p.column_mut(id).unwrap().long_name = "G".into();
        id
    });
    (p, vec![yid], gid)
}

#[test]
fn missing_values_are_counted_and_left_out_of_the_numbers() {
    // Group a: seven numbers and one missing; the table counts the missing one and computes from the seven.
    let y = vec![12.1, 14.3, f64::NAN, 11.8, 13.0, 15.2, 12.7, 13.9, 10.4, 9.8, 11.1, 10.9];
    let g = vec!["a", "a", "a", "a", "a", "a", "a", "a", "b", "b", "b", "b"];
    let (mut p, vars, gid) = project_with(y, Some(g));
    let (r, graphs) = run_graphs(&mut p, &vars, vec![gid.unwrap()], GraphArrangement::AllInOne);
    let t = r.table.unwrap();
    let n = t.headers.iter().position(|h| h == "N").unwrap();
    let mean = t.headers.iter().position(|h| h == "Mean").unwrap();
    assert_eq!(t.rows[0].0, "V a");
    assert_eq!(t.rows[0].1[n], 7.0, "the missing number is not counted in N");
    let mean_expect = (12.1 + 14.3 + 11.8 + 13.0 + 15.2 + 12.7 + 13.9) / 7.0;
    assert!((t.rows[0].1[mean] - mean_expect).abs() < 1e-12);
    // The panels are drawn and fit the page.
    assert_eq!(graphs.len(), 1);
    assert_fits(p.graph(graphs[0]).unwrap());
}

#[test]
fn a_group_of_one_row_is_left_out_and_a_group_of_two_is_drawn_with_a_note() {
    // Group one has one number, group two two, group flat five equal numbers, group empty only missing numbers.
    let y = vec![4.0, 1.0, 2.0, 5.0, 5.0, 5.0, 5.0, 5.0, f64::NAN, f64::NAN];
    let g = vec!["one", "two", "two", "flat", "flat", "flat", "flat", "flat", "empty", "empty"];
    let (mut p, vars, gid) = project_with(y, Some(g));
    let (r, graphs) = run_graphs(&mut p, &vars, vec![gid.unwrap()], GraphArrangement::PerVariable);
    let t = r.table.as_ref().unwrap();
    let names: Vec<&str> = t.rows.iter().map(|r| r.0.as_str()).collect();
    assert_eq!(names, ["V flat", "V two"], "the table keeps the groups with two or more numbers, in group order");
    assert!(r.notes.iter().any(|n| n.contains("V one") && n.contains("fewer than two")), "{:?}", r.notes);
    assert!(r.notes.iter().any(|n| n.contains("V empty") && n.contains("fewer than two")), "{:?}", r.notes);
    assert!(r.notes.iter().any(|n| n.contains("V flat") && n.contains("all numbers are equal")), "{:?}", r.notes);
    // Two numbers: the graph is made, its median interval spans the whole range (no order statistics can reach 95 %).
    assert!(r.notes.iter().any(|n| n.contains("V two") && n.contains("cannot reach 95%")), "{:?}", r.notes);
    assert_eq!(graphs.len(), 1);
    let gr = p.graph(graphs[0]).unwrap();
    // Only the group of two is drawn: one band; the flat group has no panel.
    assert_eq!(gr.layers.len(), 4);
    assert_fits(gr);
    let cells = table_of(gr);
    assert_eq!(cells.len(), 2, "one header and the one drawn row");
    // Two numbers: 1 and 2 give the median interval [1, 2] and the mean interval from t with one degree of freedom.
    let (median, _) = xy(&p, gr, 2, 1);
    assert_eq!(median, [1.0, 2.0]);
}

#[test]
fn text_and_numeric_group_columns_name_their_bands_exactly() {
    let mut p = Project::new();
    let book = p.add_workbook("kinds");
    let y = p
        .add_column(book, 0, Designation::Y, ColumnData::numeric(vec![1.0, 2.0, 3.0, 5.0, 4.0, 6.0, 7.0, 9.0]))
        .unwrap();
    let num = p
        .add_column(
            book,
            0,
            Designation::Y,
            ColumnData::numeric(vec![2023.5, 2023.5, 2023.5, 2023.5, 2024.0, 2024.0, 2024.0, 2024.0]),
        )
        .unwrap();
    p.column_mut(num).unwrap().long_name = "Year".into();
    let (_r, graphs) = run_graphs(&mut p, &[y], vec![num], GraphArrangement::AllInOne);
    let gr = p.graph(graphs[0]).unwrap();
    let labels: Vec<&str> = (0..2).map(|b| gr.layers[3 * b].labels[0].text.as_str()).collect();
    assert_eq!(labels, ["A Year=2023.5", "A Year=2024"], "the column has no long name: its display name A");
    // A text group column: the same, with the text.
    let txt = p
        .add_column(
            book,
            0,
            Designation::Y,
            ColumnData::text(["x", "x", "x", "x", "yy", "yy", "yy", "yy"].map(String::from).to_vec()),
        )
        .unwrap();
    p.column_mut(txt).unwrap().long_name = "Shift".into();
    let (_r, graphs) = run_graphs(&mut p, &[y], vec![txt], GraphArrangement::PerGroup);
    let names: Vec<String> = graphs.iter().map(|w| p.graph(*w).unwrap().long_name.clone()).collect();
    assert_eq!(names, ["Shift=x", "Shift=yy"]);
}

#[test]
fn without_a_group_column_each_variable_is_one_panel_row() {
    let (mut p, _book, vars, _g) = project();
    let (_r, graphs) = run_graphs(&mut p, &vars, Vec::new(), GraphArrangement::PerVariable);
    assert_eq!(graphs.len(), 2);
    for w in &graphs {
        let gr = p.graph(*w).unwrap();
        assert_eq!(gr.layers.len(), 4, "one band, three panels and the table");
        assert_fits(gr);
    }
    assert_eq!(p.graph(graphs[0]).unwrap().layers[0].labels[0].text, "Height");
}

#[test]
fn thirty_groups_show_eight_rows_with_a_note_and_keep_every_row_in_the_table() {
    let mut y = Vec::new();
    let mut g: Vec<String> = Vec::new();
    for k in 0..30 {
        for j in 0..(3 + k % 4) {
            y.push(10.0 + k as f64 * 0.5 + j as f64 * 0.7 + (j * j) as f64 * 0.01);
            g.push(format!("g{k:02}"));
        }
    }
    let mut p = Project::new();
    let book = p.add_workbook("thirty");
    let yid = p.add_column(book, 0, Designation::Y, ColumnData::numeric(y)).unwrap();
    p.column_mut(yid).unwrap().long_name = "V".into();
    let gid = p.add_column(book, 0, Designation::Y, ColumnData::text(g)).unwrap();
    p.column_mut(gid).unwrap().long_name = "G".into();
    for arrangement in [GraphArrangement::PerVariable, GraphArrangement::AllInOne] {
        let (r, graphs) = run_graphs(&mut p, &[yid], vec![gid], arrangement);
        assert_eq!(r.table.as_ref().unwrap().rows.len(), 30, "the table keeps every group");
        assert!(r.notes.iter().any(|n| n.contains("shows 8 of its 30 rows")), "{:?}", r.notes);
        assert_eq!(graphs.len(), 1);
        let gr = p.graph(graphs[0]).unwrap();
        assert_eq!(gr.layers.len(), 3 * 8 + 1, "eight panel rows");
        assert_fits(gr);
        assert_eq!(table_of(gr).len(), 9, "the header and the eight drawn rows");
    }
}
