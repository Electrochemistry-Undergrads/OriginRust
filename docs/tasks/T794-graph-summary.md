# T794 Graphical Summary: Per Variable, Per Group and All in One

Status: done, not merged. Built on wip/T794-graph-summary.
Size: M.

## Goal

Graphical Summary's three arrangements besides Separate Graphs. They were greyed in the window and refused by the
command line and the tool. Now each makes its graphs and one table, laid out like the picture on OriginLab's help page.

## Origin facts (documentation, not measured)

- Help page "Graphical Summary" (origin-help/graphical-summary): Per Variable, Per Group and All in One descriptions and
  the picture of the example table, group "Luxury" with the levels N and Y.
- Table columns: Luxury | N | Mean | 95% UCI | 95% LCI | SD | 95% UCI | 95% LCI | Min | Median | Max | AD | P.
- Printed row N: 226, 1339.6592, 1384.8280, 1294.4904, 344.5897, 379.6638, 315.4799, 746, 1308, 2250, 1.3753, 0.00143.
  Row Y: 114, 1333.9912, 1396.7389, 1271.2435, 338.1630, 388.8225, 299.2372, 724, 1270.5, 2324, 1.45853, 8.68148E-4.
- The median and SD interval formulas and the box chart's outlier rule are not printed.

## How it was checked

- Published rows: `crates/calc/tests/it/graph_summary_origin.rs` (`check.py test graph_summary_origin`). Mean and SD
  intervals from N, mean and SD; P from A-squared. The SD limit moves by about 1.15 times the rounding of the printed SD,
  so the test allows 1.2e-4. Checked with scipy t and chi-square quantiles.
- Table and graphs: `crates/core/tests/it/graph_summary_arrangements.rs`. Two variables by three groups of unequal size
  (7, 4, 10 numbers); expected numbers from numpy and scipy (`np.std(ddof=1)`, `t.ppf`, `chi2.ppf`,
  `anderson(...).statistic`). Covers rows and their order, panel counts, links, box chart and interval data, an
  outlier, missing values, a group of one, two, a constant one and an empty one, numeric and text group columns, no group
  column, and thirty groups (eight rows drawn, the note, every panel inside the page and no panel taking another's frame).
- Window: `crates/app/src/app/ui_tests/graph_summary_arrangements.rs` chooses each arrangement in the drop-down, ticks the
  group column, presses OK and checks the graphs; undo removes them in one step.
- Command line: `crates/cli/tests/it/analyze.rs`: `graphsummary_arrangements_make_their_graphs_from_the_command_line` and
  the changed `graphsummary_runs_from_the_command_line` (see Left: the old expectation was that per-group is refused).
- MCP: a parity case for all-in-one in `crates/mcp/tests/it/analyze_bridge.rs`.
- Pictures (CLI, `argos export`): 2 by 3 for all three arrangements, and 30 groups per variable and all in one. Looked at
  by eye: labels readable, panels inside the page, the table below the last panel.

## What it does now

- Subsets: one per variable and group. Table: Origin's columns, rows in table order. The report table names each row
  "variable group" and has the same numbers.
- Per Variable: a graph per variable, a row per group. Per Group: a graph per group, a row per variable. All in One: one
  graph, a row per subset.
- Each row: band label, histogram with normal curve, horizontal box chart with outliers and mean square, interval plot
  (mean blue, median red, estimates named). Rows of one variable share the X scale of their column (layer link, units
  Page); other variables keep their own scale.
- At most 8 rows per graph; the note says how many were left out. The graph's table lists the drawn rows.
- The window's Graph Arrangement drop-down offers all four entries (they were greyed); the command line takes
  `--arrangement separate|per-variable|per-group|all-in-one`.

## Left

- Origin's median and SD interval formulas (not printed). Argos uses the same formulas as Separate Graphs.
- Origin's box chart whisker and outlier rule: Argos uses Tukey's 1.5 interquartile ranges, our choice.
- The table under the panels is a text table, not Origin's table object; the layout, sizes and fonts are Argos's own.
- The X title is printed on the bottom row of each column only.
- Rows beyond eight per graph are not drawn (in the table on the sheet, all rows).
