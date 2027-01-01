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
        // The box chart: box, median, two whiskers, the mean mark and the two whisker end caps (added with the caps).
        assert_eq!(gr.layers[3 * band + 1].plots.len(), 7, "box, median, two whiskers, the mean mark and two caps");
        // The intervals: the two lines, the two estimates and the four end caps.
        assert_eq!(gr.layers[3 * band + 2].plots.len(), 8, "intervals, estimates and their four end caps");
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
    // Two bands: the flat group (first, no panels, its row in the table) and the group of two.
    assert_eq!(gr.layers.len(), 7);
    assert!(gr.layers[0].plots.is_empty() && gr.layers[1].plots.is_empty(), "the flat group has no panel");
    assert_fits(gr);
    let cells = table_of(gr);
    assert_eq!(cells.len(), 3, "one header and the two rows");
    // Two numbers: 1 and 2 give the median interval [1, 2] (the group of two is the second band).
    let (median, _) = xy(&p, gr, 5, 1);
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

fn groups_of(k: usize, rows_per_group: impl Fn(usize) -> usize) -> (Vec<f64>, Vec<String>) {
    let mut y = Vec::new();
    let mut g: Vec<String> = Vec::new();
    for j0 in 0..k {
        for j in 0..rows_per_group(j0) {
            y.push(10.0 + j0 as f64 * 0.5 + j as f64 * 0.7 + (j * j) as f64 * 0.01);
            g.push(format!("g{j0:02}"));
        }
    }
    (y, g)
}

fn one_variable_by(y: Vec<f64>, g: Vec<String>) -> (Project, ColumnId, ColumnId) {
    let mut p = Project::new();
    let book = p.add_workbook("groups");
    let yid = p.add_column(book, 0, Designation::Y, ColumnData::numeric(y)).unwrap();
    p.column_mut(yid).unwrap().long_name = "V".into();
    let gid = p.add_column(book, 0, Designation::Y, ColumnData::text(g)).unwrap();
    p.column_mut(gid).unwrap().long_name = "G".into();
    (p, yid, gid)
}

#[test]
fn thirty_groups_are_all_drawn_in_one_graph() {
    let (y, g) = groups_of(30, |k| 3 + k % 4);
    let (mut p, yid, gid) = one_variable_by(y, g);
    for arrangement in [GraphArrangement::PerVariable, GraphArrangement::AllInOne] {
        let (r, graphs) = run_graphs(&mut p, &[yid], vec![gid], arrangement);
        assert_eq!(r.table.as_ref().unwrap().rows.len(), 30, "the table keeps every group");
        assert!(r.notes.iter().all(|n| !n.contains("rows are drawn on")), "{:?}", r.notes);
        assert_eq!(graphs.len(), 1, "{arrangement:?}: thirty rows fit one graph");
        let gr = p.graph(graphs[0]).unwrap();
        assert_eq!(gr.layers.len(), 3 * 30 + 1, "thirty panel rows and the table");
        assert_fits(gr);
        assert_eq!(table_of(gr).len(), 31, "the header and the thirty rows");
    }
}

#[test]
fn more_rows_than_one_graph_holds_continue_on_a_second_graph_with_every_row() {
    let (y, g) = groups_of(45, |k| 2 + k % 3);
    let (mut p, yid, gid) = one_variable_by(y, g);
    let (r, graphs) = run_graphs(&mut p, &[yid], vec![gid], GraphArrangement::PerVariable);
    assert_eq!(r.table.as_ref().unwrap().rows.len(), 45, "the table keeps every group");
    assert_eq!(graphs.len(), 2, "forty rows on the first graph, five on the second");
    assert!(r.notes.iter().any(|n| n.contains("45 rows are drawn on 2 graphs")), "{:?}", r.notes);
    let (first, second) = (p.graph(graphs[0]).unwrap(), p.graph(graphs[1]).unwrap());
    assert_eq!(first.layers.len(), 3 * 40 + 1);
    assert_eq!(second.layers.len(), 3 * 5 + 1);
    assert_eq!(table_of(first).len(), 41, "the header and forty rows");
    assert_eq!(table_of(second).len(), 6, "the header and five rows");
    assert_eq!(table_of(second)[1][0], "g40", "the second graph continues the table");
    assert_eq!(second.long_name, format!("{} (2)", first.long_name));
    assert_fits(first);
    assert_fits(second);
}

#[test]
fn a_constant_group_keeps_its_table_row_and_its_label_without_panels() {
    let mut y = vec![5.0, 5.0, 5.0];
    let mut g = vec!["flat".to_string(); 3];
    for (i, v) in [1.0, 2.0, 4.0, 7.0].into_iter().enumerate() {
        y.push(v + i as f64 * 0.1);
        g.push("moving".into());
    }
    let (mut p, yid, gid) = one_variable_by(y, g);
    let (r, graphs) = run_graphs(&mut p, &[yid], vec![gid], GraphArrangement::PerVariable);
    let rows: Vec<&str> = r.table.as_ref().unwrap().rows.iter().map(|r| r.0.as_str()).collect();
    assert_eq!(rows, ["V flat", "V moving"]);
    let flat = |r: &argos_core::analysis::Report| r.notes.iter().find(|n| n.contains("V flat: all numbers")).cloned();
    assert_eq!(
        flat(&r).as_deref(),
        Some("V flat: all numbers are equal, so its panels are not drawn; its row is in the table.")
    );
    let gr = p.graph(graphs[0]).unwrap();
    assert!(gr.layers[0].labels.iter().any(|l| l.text == "G=flat"), "its label stays above its panels");
    assert_eq!(table_of(gr).len(), 3, "the header and both rows");
    assert_eq!(gr.layers[1].plots.len(), 0, "no box chart for the constant group");
    assert_fits(gr);
    // Separate Graphs has no panels and no row under a graph: there the note says that no graph was made.
    let (r, graphs) = run_graphs(&mut p, &[yid], vec![gid], GraphArrangement::SeparateGraphs);
    assert_eq!(graphs.len(), 1);
    assert_eq!(flat(&r).as_deref(), Some("V flat: all numbers are equal, no graph was made."));
}

#[test]
fn a_constant_group_has_no_axes_and_leaves_the_scale_to_the_other_groups() {
    use argos_core::graph::AxisSide;
    // Constant groups before, between and after two groups with spread, and a variable that is constant throughout.
    let mut y = Vec::new();
    let mut g = Vec::new();
    for (group, values) in [
        ("a", [700.0, 700.0, 700.0]),
        ("b", [1.0, 2.0, 4.0]),
        ("c", [5.0, 5.0, 5.0]),
        ("d", [3.0, 6.0, 7.0]),
        ("e", [0.0, 0.0, 0.0]),
    ] {
        for v in values {
            y.push(v);
            g.push(group.to_string());
        }
    }
    let n = y.len();
    let (mut p, yid, gid) = one_variable_by(y, g);
    let book = p.workbooks().next().unwrap().id;
    let still = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![9.0; n])).unwrap();
    let (_r, graphs) = run_graphs(&mut p, &[yid, still], vec![gid], GraphArrangement::AllInOne);
    let gr = p.graph(graphs[0]).unwrap();
    assert_fits(gr);
    for band in 0..10 {
        for layer in &gr.layers[3 * band..3 * band + 3] {
            let drawn = band == 1 || band == 3;
            let shown = [&layer.x_axis, &layer.y_axis].map(|a| a.side != AxisSide::Hidden);
            assert_eq!(shown, [drawn; 2], "the axes of row {band}");
            assert_eq!(layer.plots.is_empty(), !drawn, "the plots of row {band}");
            // The second group follows the first one that is drawn, not the constant one above it.
            assert_eq!(layer.link.is_some(), band == 3, "the link of row {band}");
            assert_eq!(layer.x_axis.show_tick_labels, !drawn || band == 3, "the tick labels of row {band}");
        }
    }
    assert_eq!(gr.layers[9].link.as_ref().unwrap().parent, 3);
    assert_eq!(gr.layers[9].x_axis.title.as_deref(), Some("V"), "the X title is under the last row that is drawn");
    // The legend is with the first row that is drawn (its marks are that row's), above the panels all the same.
    let legend: Vec<_> = gr.layers[5].labels.iter().filter(|l| l.text.starts_with(r"\l(")).collect();
    assert_eq!(legend.len(), 2);
    let top = |k: usize, y: f64| gr.layers[k].frame.top + y * gr.layers[k].frame.height;
    let heading = gr.layers[2].labels.iter().find(|l| l.text == "95% CI").unwrap();
    let (heading, first) = (top(2, heading.y), top(2, gr.layers[2].labels[0].y));
    for l in legend {
        assert!(top(5, l.y) > heading && top(5, l.y) < first, "the legend is between the heading and the first row");
    }
    // Nothing but constant groups: the labels and the table, no axes and no legend.
    let (_r, graphs) = run_graphs(&mut p, &[still], vec![gid], GraphArrangement::PerVariable);
    let gr = p.graph(graphs[0]).unwrap();
    assert_eq!(table_of(gr).len(), 6);
    assert!(gr.layers.iter().all(|l| l.x_axis.side == AxisSide::Hidden && l.y_axis.side == AxisSide::Hidden));
    assert!(gr.layers.iter().flat_map(|l| &l.labels).all(|l| !l.text.contains(r"\l(")));
}

#[test]
fn two_variables_with_the_same_name_do_not_share_an_x_scale() {
    // Two columns both called "Weight": one near 1000, one near 3 (as in a file with two "Weight" columns).
    let mut p = Project::new();
    let book = p.add_workbook("dups");
    let mut big = Vec::new();
    let mut small = Vec::new();
    let mut g = Vec::new();
    for (i, grp) in ["a", "b"].iter().enumerate() {
        for j in 0..6 {
            big.push(1000.0 + (i * 6 + j) as f64 * 3.0);
            small.push(3.0 + (i * 6 + j) as f64 * 0.01);
            g.push(grp.to_string());
        }
    }
    let first = p.add_column(book, 0, Designation::Y, ColumnData::numeric(big)).unwrap();
    p.column_mut(first).unwrap().long_name = "Weight".into();
    let second = p.add_column(book, 0, Designation::Y, ColumnData::numeric(small)).unwrap();
    p.column_mut(second).unwrap().long_name = "Weight".into();
    let gid = p.add_column(book, 0, Designation::Y, ColumnData::text(g)).unwrap();
    p.column_mut(gid).unwrap().long_name = "G".into();
    let (_r, graphs) = run_graphs(&mut p, &[first, second], vec![gid], GraphArrangement::AllInOne);
    let gr = p.graph(graphs[0]).unwrap();
    // Rows 0-1 are the first column's groups, rows 2-3 the second's. Row 2 starts its own X scale: no link to row 0.
    assert!(gr.layers[6].link.is_none(), "the second variable's first panel is not linked to the first variable");
    assert!(gr.layers[9].link.as_ref().is_some_and(|l| l.parent == 6), "its second group follows its own first panel");
    assert!(
        gr.layers[3].link.as_ref().is_some_and(|l| l.parent == 0),
        "the first variable's second group follows its first"
    );
}

/// Advance widths of Arial Bold in em, from the font's own table.
fn arial_bold(text: &str) -> f64 {
    let one = |c: char| match c {
        ' ' | '.' | ',' | '/' | '\\' | 'i' | 'j' | 'l' | 'I' => 0.278,
        '(' | ')' | '-' | 'f' | 't' => 0.333,
        '*' | 'r' => 0.389,
        'z' => 0.5,
        '0'..='9' | 'a' | 'c' | 'e' | 'k' | 's' | 'v' | 'x' | 'y' | 'J' => 0.556,
        '=' => 0.584,
        'b' | 'd' | 'g' | 'h' | 'n'..='q' | 'u' | 'F' | 'L' | 'T' | 'Z' => 0.611,
        'E' | 'P' | 'S' | 'V' | 'X' | 'Y' => 0.667,
        'A'..='D' | 'H' | 'K' | 'N' | 'R' | 'U' => 0.722,
        'G' | 'O' | 'Q' | 'w' => 0.778,
        'M' => 0.833,
        'm' | '%' => 0.889,
        'W' => 0.944,
        _ => panic!("no width for {c:?}"),
    };
    text.chars().map(one).sum()
}

#[test]
fn the_title_axis_titles_and_labels_fit_their_space_even_with_long_names() {
    let long = "Northern plant line number one measured in winter";
    let mut p = Project::new();
    let book = p.add_workbook("long");
    let mut y = Vec::new();
    let mut g = Vec::new();
    for k in 0..4 {
        for j in 0..4 {
            y.push(1e6 + (k * 4 + j) as f64 * 1234.5);
            g.push(format!("A very long group name number {k} with more text than fits"));
        }
    }
    let yid = p.add_column(book, 0, Designation::Y, ColumnData::numeric(y)).unwrap();
    p.column_mut(yid).unwrap().long_name = long.into();
    p.column_mut(yid).unwrap().units = "mg/(L h) per square centimetre".into();
    let gid = p.add_column(book, 0, Designation::Y, ColumnData::text(g)).unwrap();
    p.column_mut(gid).unwrap().long_name = "Manufacturing site and production line identifier".into();
    for arrangement in [GraphArrangement::PerVariable, GraphArrangement::PerGroup, GraphArrangement::AllInOne] {
        let (_r, graphs) = run_graphs(&mut p, &[yid], vec![gid], arrangement);
        for w in graphs {
            let gr = p.graph(w).unwrap();
            assert_fits(gr);
            // Inches in Arial Bold. Every text stays on the page (its start plus its width) and in its space: a band
            // label or X title in its panel's width, a title in the page's text width.
            let inches = |text: &str, pt: f64| arial_bold(text) * pt / 72.0;
            let panels = gr.layers.len() - 1;
            for (k, layer) in gr.layers[..panels].iter().enumerate() {
                let width = layer.frame.width * 11.0;
                let left = layer.frame.left * 11.0;
                for t in &layer.labels {
                    let size = t.font.size_pt;
                    let start = left + t.x * width;
                    assert!(start + inches(&t.text, size) <= 10.95, "layer {k}: {:?} runs off the page", t.text);
                    if size >= 14.0 {
                        assert!(inches(&t.text, size) <= 9.8, "the title {:?} is wider than the text area", t.text);
                    } else {
                        assert!(
                            inches(&t.text, size) <= width + 1e-9,
                            "layer {k}: {:?} is wider than its panel",
                            t.text
                        );
                    }
                }
                if let Some(title) = &layer.x_axis.title {
                    assert!(inches(title, 9.0) <= width + 1e-9, "layer {k}: X title {title:?} is wider than its panel");
                }
            }
            let table = gr.layers.last().unwrap().labels.iter().find(|t| t.table).unwrap();
            let (cells, pt) = (table.cells(), table.font.size_pt);
            let cols = cells.iter().map(Vec::len).max().unwrap();
            let total: f64 = (0..cols)
                .map(|c| {
                    let widest =
                        cells.iter().map(|r| inches(r.get(c).map_or("", String::as_str), pt)).fold(0.0, f64::max);
                    // As the plot crate draws a table: 0.4 em on each side of a cell.
                    widest.max(2.5 * pt / 72.0) + 0.8 * pt / 72.0
                })
                .sum();
            assert!(total <= 9.8, "the table is {total:.2} in wide, the page holds 9.8");
        }
    }
}

#[test]
fn the_page_has_the_headings_the_legend_and_a_band_label_above_each_panel() {
    let (mut p, _book, vars, g) = project();
    p.column_mut(vars[0]).unwrap().units = "cm".into();
    let (_r, graphs) = run_graphs(&mut p, &vars, vec![g], GraphArrangement::PerVariable);
    let gr = p.graph(graphs[0]).unwrap();
    let text =
        |k: usize| -> Vec<&str> { gr.layers[k].labels.iter().filter(|l| !l.table).map(|l| l.text.as_str()).collect() };
    // The headings of the three columns, above the first row.
    assert!(text(0).contains(&"Distribution"), "{:?}", text(0));
    assert!(text(1).contains(&"Detect Outliers"), "{:?}", text(1));
    assert!(text(2).contains(&"95% CI"), "{:?}", text(2));
    // The legend under the last heading: before each word the mark of that estimate's plot, the mean's blue and the
    // median's red.
    let legend: Vec<&str> = text(2).into_iter().filter(|t| t.ends_with("Mean") || t.ends_with("Median")).collect();
    assert_eq!(legend, [r"\l(3) Mean", r"\l(4) Median"]);
    for (k, name, color) in [(2, "Mean", (70, 120, 190)), (3, "Median", (200, 30, 30))] {
        let plot = &gr.layers[2].plots[k];
        assert_eq!((plot.label.as_deref(), plot.kind), (Some(name), PlotKind::Scatter));
        assert_eq!(plot.symbol.color, argos_core::color::Color::rgb(color.0, color.1, color.2), "{name}");
    }
    // The row's label above each of its three panels: "Lot=a" over the first row, "Lot=b" over the second.
    for k in 0..3 {
        assert!(text(k).contains(&"Lot=a"), "layer {k}: {:?}", text(k));
        assert!(text(3 + k).contains(&"Lot=b"), "layer {}: {:?}", 3 + k, text(3 + k));
    }
    assert_eq!(gr.layers[0].labels.iter().find(|l| l.font.size_pt >= 14.0).unwrap().text, "Summary of Height");
    // X tick labels and the X title only under the last row of the variable; the title carries the units.
    assert!(!gr.layers[0].x_axis.show_tick_labels, "no tick labels above the last row");
    assert_eq!(gr.layers[0].x_axis.title.as_deref(), Some(""), "no title above the last row");
    assert!(gr.layers[6].x_axis.show_tick_labels, "tick labels under the last row");
    assert_eq!(gr.layers[6].x_axis.title.as_deref(), Some("Height (cm)"));
    assert_eq!(gr.layers[7].x_axis.title.as_deref(), Some("Height (cm)"), "the interval plot is titled as well");
}

#[test]
fn the_histogram_counts_and_the_normal_curve_are_the_numbers_of_the_bins() {
    let (mut p, _book, vars, g) = project();
    let (_r, graphs) = run_graphs(&mut p, &vars[..1], vec![g], GraphArrangement::PerVariable);
    let gr = p.graph(graphs[0]).unwrap();
    // Group a of Height: seven numbers. The bars' centres and counts, and the curve's X and Y.
    let (centres, counts) = xy(&p, gr, 0, 0);
    let (curve_x, curve_y) = xy(&p, gr, 0, 1);
    let w = centres[1] - centres[0];
    let edges: Vec<f64> = centres.iter().map(|c| c - w / 2.0).chain([centres[centres.len() - 1] + w / 2.0]).collect();
    // Counted again from the values, bin by bin (the last bin takes its upper edge too), as numpy.histogram does.
    let values: Vec<f64> = (0..7).map(|i| HEIGHT[i]).collect();
    let last = edges.len() - 2;
    let mut want = vec![0.0; last + 1];
    for v in &values {
        let bin =
            (0..=last).find(|&i| *v >= edges[i] && (*v < edges[i + 1] || (i == last && *v <= edges[i + 1]))).unwrap();
        want[bin] += 1.0;
    }
    assert_eq!(counts, want, "the bars count the numbers of their bins");
    assert_eq!(counts.iter().sum::<f64>(), 7.0, "every number is counted once");
    // The curve is the count per bin of the normal density with the group's mean and SD, times N and the bin width.
    // Reference (scipy, `norm.pdf(x, mean, sd) * 7 * 1`, with the mean and SD of the seven numbers from numpy). It
    // covers the panel's bins and spans the variable's whole range over its groups, 9.1 to 18, and 3 % beyond it.
    assert!((w - 1.0).abs() < 1e-12, "bin width {w}");
    assert!(curve_x[0] <= edges[0] + 1e-12 && *curve_x.last().unwrap() >= edges[last + 1] - 1e-12);
    for (x, want) in [
        (8.833, 0.003306487585407456),
        (12.053_604_210_235_95, 1.374_710_835_780_176_5),
        (13.285_714_285_714_288, 2.266_514_996_012_728),
        (14.517_824_361_192_627, 1.374_710_835_780_176_5),
        (16.365_989_474_410_135, 0.099_583_718_936_268_76),
        (18.267, 0.0006398754170500423),
    ] {
        let at = curve_x.iter().position(|v| (v - x).abs() < 1e-9).unwrap_or_else(|| panic!("no point at {x}"));
        assert!((curve_y[at] - want).abs() <= 1e-9 * want, "at {x}: {} against scipy {want}", curve_y[at]);
    }
}

#[test]
fn a_narrow_group_beside_a_distant_one_keeps_its_smooth_normal_curve() {
    // Ten numbers near 10, ten near 12 with a hundredth of a spread, thirty-one near 1000 with one far from the others.
    let mut y = Vec::new();
    let mut g = Vec::new();
    for j in 0..10 {
        for (group, v) in [("a", 10.0 + 0.5 * f64::from(j * j % 7)), ("b", 12.0 + 0.01 * f64::from(j * j % 7))] {
            y.push(v);
            g.push(group.to_string());
        }
        y.extend([1000.0 + f64::from(j), 1003.0 - f64::from(j), 1001.0]);
        g.extend(["c", "c", "c"].map(String::from));
    }
    y.push(1200.0);
    g.push("c".into());
    let (mut p, yid, gid) = one_variable_by(y, g);
    let (r, graphs) = run_graphs(&mut p, &[yid], vec![gid], GraphArrangement::PerVariable);
    let gr = p.graph(graphs[0]).unwrap();
    let table = r.table.unwrap();
    let ends: Vec<(f64, f64)> = (0..3).map(|b| xy(&p, gr, 3 * b, 1).0).map(|x| (x[0], x[x.len() - 1])).collect();
    assert!(ends[0].0 <= 10.0 && ends[0].1 >= 1200.0, "the whole range: {ends:?}");
    for (band, (name, row)) in table.rows.iter().enumerate() {
        assert_eq!(ends[band], ends[0], "{name}: every curve spans the variable's range");
        let (centres, _) = xy(&p, gr, 3 * band, 0);
        let (x, y) = xy(&p, gr, 3 * band, 1);
        let (n, mean, sd, width) = (row[0], row[1], row[4], centres[1] - centres[0]);
        let top = n * width / (sd * std::f64::consts::TAU.sqrt());
        let highest = y.iter().copied().fold(0.0, f64::max);
        assert!((highest - top).abs() <= 1e-3 * top, "{name}: the highest point {highest}, the density {top}");
        assert!(x.windows(2).all(|w| w[0] < w[1]), "{name}: X ascends");
        // Smooth: a line through the neighbours of a point passes it by, and the curve is drawn right between points.
        let density = |x: f64| top * (-0.5 * ((x - mean) / sd).powi(2)).exp();
        for k in 1..x.len() {
            let middle = (x[k - 1] + x[k]) / 2.0;
            let drawn = (y[k - 1] + y[k]) / 2.0;
            assert!((drawn - density(middle)).abs() <= 1e-3 * top, "{name}: {drawn} at {middle}");
            if k + 1 < x.len() {
                let line = y[k - 1] + (y[k + 1] - y[k - 1]) * (x[k] - x[k - 1]) / (x[k + 1] - x[k - 1]);
                assert!((line - y[k]).abs() <= 2e-3 * top, "{name}: the curve has a corner at {}", x[k]);
            }
        }
    }
}

#[test]
fn the_tick_labels_of_the_narrow_panels_have_room() {
    // Heights from 160 to 190: the axis' own step of 2 would put 15 labels under a panel two inches wide.
    let y: Vec<f64> = (0..36).map(|i| 160.0 + f64::from(i * i % 31)).collect();
    let g: Vec<String> = (0..36).map(|i| ["a", "b", "c"][i % 3].to_string()).collect();
    let (mut p, yid, gid) = one_variable_by(y, g);
    let (_r, graphs) = run_graphs(&mut p, &[yid], vec![gid], GraphArrangement::PerVariable);
    let gr = p.graph(graphs[0]).unwrap();
    for (col, most) in [(1, 7.0), (2, 5.0)] {
        let steps: Vec<Option<f64>> = (0..3).map(|b| gr.layers[3 * b + col].x_axis.major_step).collect();
        let step = steps[0].expect("a step of its own");
        assert_eq!(steps, [Some(step); 3], "one step for the column");
        let xs: Vec<f64> = (0..3)
            .flat_map(|b| (0..4).flat_map(move |j| [(b, j)]))
            .flat_map(|(b, j)| xy(&p, gr, 3 * b + col, j).0)
            .collect();
        let span = xs.iter().copied().fold(0.0, f64::max) - xs.iter().copied().fold(f64::INFINITY, f64::min);
        assert!(span / step <= most && span / step >= 1.0, "column {col}: step {step} for {span}");
    }
}

/// The X ticks of a panel fit it: the labels of the axis' step, each about `label_in` inches wide, give no more than
/// the panel's width in all. The X ticks of a column share one step, so the data are those of all its panels (every
/// third layer). A step of its own draws the multiples of the step around the data, as the plot does; the automatic
/// range is the axis' own, with its margins.
fn assert_ticks_have_room(p: &Project, gr: &Graph, layer: usize, width_in: f64, label_in: f64) {
    let plot_xs = |pl: &argos_core::graph::Plot| {
        pl.x.map(|id| p.column(id).unwrap().numeric().unwrap().to_vec()).unwrap_or_default()
    };
    let xs: Vec<f64> = gr
        .layers
        .iter()
        .enumerate()
        .filter(|(k, _)| k % 3 == layer % 3)
        .flat_map(|(_, l)| l.plots.iter().flat_map(plot_xs))
        .collect();
    let lo = xs.iter().copied().fold(f64::INFINITY, f64::min);
    let hi = xs.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let axis = &gr.layers[layer].x_axis;
    let (min, max, step) = match axis.major_step {
        Some(step) => ((lo / step + 1e-9).floor() * step, (hi / step - 1e-9).ceil() * step, step),
        None => argos_core::autorange::linear_range_edges(lo, hi, axis.rescale_margin_pct, true, true),
    };
    let labels = (max - min) / step;
    assert!(labels * label_in <= width_in, "layer {layer}: step {step} puts {labels:.1} labels in {width_in} in");
}

#[test]
fn short_labels_under_an_interval_plot_keep_the_step_of_ten() {
    // Means from 157 to 191: a step of 10 draws 150 to 200, five intervals of 0.4 in for labels about 0.19 in wide.
    let ends = [157.0, 174.0, 190.9];
    let y: Vec<f64> = (0..36).map(|i| ends[i % 3] + 0.01 * f64::from((i / 3) as u32 % 4)).collect();
    let g: Vec<String> = (0..36).map(|i| ["a", "b", "c"][i % 3].to_string()).collect();
    let (mut p, yid, gid) = one_variable_by(y, g);
    let (_r, graphs) = run_graphs(&mut p, &[yid], vec![gid], GraphArrangement::PerVariable);
    let gr = p.graph(graphs[0]).unwrap();
    for b in 0..3 {
        assert_eq!(gr.layers[3 * b + 2].x_axis.major_step, Some(10.0), "row {b}");
    }
}

#[test]
fn the_tick_labels_of_a_narrow_span_at_a_large_offset_have_room() {
    // 123456368.56 to 123456375.99: a step of 5 draws 123456365 to 123456380, three intervals under a panel 2 in wide
    // (about 0.81 in per label at 8 pt). The margined range alone would have looked as if it fitted.
    // Three groups, each about one value (with tiny steps): their means and intervals run from the low end to the high.
    let ends = [368.56, 372.0, 375.99];
    let y: Vec<f64> = (0..36).map(|i| 123_456_000.0 + ends[i % 3] + 0.01 * f64::from((i / 3) as u32 % 4)).collect();
    let g: Vec<String> = (0..36).map(|i| ["a", "b", "c"][i % 3].to_string()).collect();
    let (mut p, yid, gid) = one_variable_by(y, g);
    let (_r, graphs) = run_graphs(&mut p, &[yid], vec![gid], GraphArrangement::PerVariable);
    let gr = p.graph(graphs[0]).unwrap();
    for b in 0..3 {
        for (col, width) in [(0, 3.8), (1, 3.0), (2, 2.0)] {
            assert_ticks_have_room(&p, gr, 3 * b + col, width, 0.84);
        }
    }
}

#[test]
fn the_tick_labels_of_huge_numbers_with_a_small_spread_have_room_per_variable() {
    // 123456789 +/- 30: the labels read 1.23456789x10^8, about 0.84 in wide at 8 pt.
    let y: Vec<f64> = (0..36).map(|i| 123_456_789.0 + f64::from(i * i % 61) - 30.0).collect();
    let g: Vec<String> = (0..36).map(|i| ["a", "b", "c"][i % 3].to_string()).collect();
    let (mut p, yid, gid) = one_variable_by(y, g);
    let (_r, graphs) = run_graphs(&mut p, &[yid], vec![gid], GraphArrangement::PerVariable);
    let gr = p.graph(graphs[0]).unwrap();
    for b in 0..3 {
        for (col, width) in [(0, 3.8), (1, 3.0), (2, 2.0)] {
            assert_ticks_have_room(&p, gr, 3 * b + col, width, 0.84);
        }
    }
}

#[test]
fn the_tick_labels_of_huge_numbers_with_a_small_spread_have_room_in_separate_graphs() {
    let y: Vec<f64> = (0..36).map(|i| 123_456_789.0 + f64::from(i * i % 61) - 30.0).collect();
    let g: Vec<String> = (0..36).map(|i| ["a", "b", "c"][i % 3].to_string()).collect();
    let (mut p, yid, gid) = one_variable_by(y, g);
    let (_r, graphs) = run_graphs(&mut p, &[yid], vec![gid], GraphArrangement::SeparateGraphs);
    assert_eq!(graphs.len(), 3);
    for w in graphs {
        let gr = p.graph(w).unwrap();
        // Frames of the two linear panels: 0.42 of the page's 11 in; the labels at 11 pt are 0.84 * 11 / 8 wide.
        for layer in 0..2 {
            assert_ticks_have_room(&p, gr, layer, 0.42 * 11.0, 0.84 * 11.0 / 8.0);
        }
    }
}

#[test]
fn the_units_stay_in_the_x_title_of_a_narrow_panel_when_the_name_is_long() {
    let long = "Northern plant line number one measured in winter";
    let y: Vec<f64> = (0..12).map(|i| 1e6 + f64::from(i) * 1234.5).collect();
    let g: Vec<String> = (0..12).map(|i| format!("group {}", i / 4)).collect();
    let (mut p, yid, gid) = one_variable_by(y, g);
    p.column_mut(yid).unwrap().long_name = long.into();
    p.column_mut(yid).unwrap().units = "mg/L".into();
    let (_r, graphs) = run_graphs(&mut p, &[yid], vec![gid], GraphArrangement::PerVariable);
    let gr = p.graph(graphs[0]).unwrap();
    // The last row of the variable holds the X titles: its three panels, 3.8, 3.0 and 2.0 in wide.
    let last = 3 * 2;
    for (col, width) in [(0, 3.8), (1, 3.0), (2, 2.0)] {
        let title = gr.layers[last + col].x_axis.title.clone().expect("an X title");
        assert!(title.ends_with(" (mg/L)"), "{title:?} keeps its unit");
        assert!(arial_bold(&title) * 9.0 / 72.0 <= width + 1e-9, "{title:?} is wider than {width} in");
    }
    let narrow = gr.layers[last + 2].x_axis.title.clone().unwrap();
    assert!(narrow.contains("..."), "{narrow:?} is shortened");
}

#[test]
fn small_numbers_keep_their_digits_in_the_table_under_the_panels() {
    let y = [3.269e-4, 3.232e-4, 3.312e-4, 2.95e-4, 3.0e-4, 0.0123, 0.0456, 0.0789, 0.0987, 0.0511];
    let g = ["a", "a", "a", "a", "a", "b", "b", "b", "b", "b"].map(String::from).to_vec();
    let (mut p, yid, gid) = one_variable_by(y.to_vec(), g);
    let (_r, graphs) = run_graphs(&mut p, &[yid], vec![gid], GraphArrangement::PerVariable);
    let cells = table_of(p.graph(graphs[0]).unwrap());
    // numpy and scipy: np.mean, np.std(ddof=1), scipy.stats.t.interval, chi2.ppf; six significant digits.
    let want = [
        [
            "a",
            "5",
            "0.00031526",
            "0.000335813",
            "0.000294707",
            "1.65526E-5",
            "4.75648E-5",
            "9.9172E-6",
            "0.000295",
            "0.0003232",
            "0.0003312",
            "",
            "",
        ],
        [
            "b",
            "5",
            "0.05732",
            "0.0984116",
            "0.0162284",
            "0.033094",
            "0.0950974",
            "0.0198277",
            "0.0123",
            "0.0511",
            "0.0987",
            "",
            "",
        ],
    ];
    assert_eq!(cells[1..], want);
}

#[test]
fn cut_labels_and_rows_of_different_groups_stay_different() {
    // Two variables and two group columns, all with names far longer than their space.
    let mut p = Project::new();
    let book = p.add_workbook("long");
    let sites = [
        "Northern plant line number one (night shift)",
        "Northern plant line number one (day shift)",
        "Northern plant line number two (day shift)",
        "Short",
    ];
    let (mut y, mut site, mut batch) = (Vec::new(), Vec::new(), Vec::new());
    for (k, s) in sites.iter().enumerate() {
        for b in ["N", "The batch of the third week of the year"] {
            for j in 0..4 {
                y.push(1e6 + (k * 7 + j * j) as f64 * 1234.5);
                site.push(s.to_string());
                batch.push(b.to_string());
            }
        }
    }
    let mut column = |name: &str, data| {
        let id = p.add_column(book, 0, Designation::Y, data).unwrap();
        p.column_mut(id).unwrap().long_name = name.into();
        id
    };
    let small = y.iter().map(|v| v * 1e-9).collect();
    let vars = [
        column("Total oxygen consumption of the control electrode after conditioning", ColumnData::numeric(y)),
        column("Total oxygen consumption of the counter electrode", ColumnData::numeric(small)),
    ];
    let site = column("Manufacturing site and production line identifier", ColumnData::text(site));
    let batch = column("Batch", ColumnData::text(batch));
    for groups in [vec![site], vec![site, batch], vec![batch, site]] {
        for arrangement in [GraphArrangement::PerVariable, GraphArrangement::PerGroup, GraphArrangement::AllInOne] {
            let (_r, graphs) = run_graphs(&mut p, &vars, groups.clone(), arrangement);
            let mut titles = std::collections::BTreeSet::new();
            for w in &graphs {
                let gr = p.graph(*w).unwrap();
                let rows = (gr.layers.len() - 1) / 3;
                for col in 0..3 {
                    let labels: std::collections::BTreeSet<&str> =
                        (0..rows).map(|b| gr.layers[3 * b + col].labels[0].text.as_str()).collect();
                    assert_eq!(labels.len(), rows, "{arrangement:?} column {col}: {labels:#?}");
                }
                let cells = table_of(gr);
                let first: std::collections::BTreeSet<&str> = cells.iter().map(|r| r[0].as_str()).collect();
                assert_eq!(first.len(), rows + 1, "{arrangement:?}: {first:#?}");
                titles.insert(gr.layers[0].labels.iter().find(|l| l.font.size_pt >= 14.0).unwrap().text.clone());
            }
            assert_eq!(titles.len(), graphs.len(), "{arrangement:?}: {titles:#?}");
        }
    }
    // A value that fits alone is whole, in the narrowest panel too.
    let (_r, graphs) = run_graphs(&mut p, &vars, vec![batch], GraphArrangement::AllInOne);
    let gr = p.graph(graphs[0]).unwrap();
    let label = &gr.layers[2].labels[0].text;
    assert!(label.starts_with("Tot") && label.contains("...") && label.ends_with(" Batch=N"), "{label}");
}
