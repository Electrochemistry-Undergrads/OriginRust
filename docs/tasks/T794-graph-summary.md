# T794 Graphical Summary: Per Variable, Per Group and All in One

Status: done 2026-12-27.
Size: M.

## Goal

Graphical Summary's three arrangements besides Separate Graphs. They were greyed in the window and refused by the
command line and the tool. Now each makes its graphs and one table, laid out like the picture on OriginLab's help page
(Argos's own geometry, marks and colours; see spec 22.5 for what follows the page and what does not).

## Origin facts (documentation, not measured)

- Help page "Graphical Summary" (origin-help/graphical-summary): Per Variable, Per Group and All in One descriptions and
  the picture of the example table, group "Luxury" with the levels N and Y.
- Table columns: Luxury | N | Mean | 95% UCI | 95% LCI | SD | 95% UCI | 95% LCI | Min | Median | Max | AD | P.
- Printed row N: 226, 1339.6592, 1384.8280, 1294.4904, 344.5897, 379.6638, 315.4799, 746, 1308, 2250, 1.3753, 0.00143.
  Row Y: 114, 1333.9912, 1396.7389, 1271.2435, 338.1630, 388.8225, 299.2372, 724, 1270.5, 2324, 1.45853, 8.68148E-4.
- The dialog's picture shows the default level 95. The titles are "Summary of" and the variable; the legend has a mark
  before "Mean" and "Median".
- The median interval formula is not printed (the picture draws it without numbers). The SD interval is printed and
  matches the chi-square interval. The box chart's outlier rule is not printed.

## How it was checked

- Published rows: `crates/calc/tests/it/graph_summary_origin.rs` (`check.py test graph_summary_origin`). Mean and SD
  intervals from N, mean and SD; P from A-squared, also for two more printed A-squared values (their P-values are hard to
  read or cut off in the picture; one reference is the formula worked out in python). The SD limit moves by
  about 1.15 times the rounding of the printed SD, so the test allows 1.2e-4; the P-value of an A-squared printed to four
  decimals is allowed 3e-4 relative.
- Table and graphs: `crates/core/tests/it/graph_summary_arrangements.rs`. Two variables by three groups of unequal size
  (7, 4, 10 numbers); expected numbers from numpy and scipy. Covers the rows and their order, panels, links, box chart
  and interval data, an outlier, missing values, groups of one and two numbers, a constant group, numeric and text group
  columns, no group column, thirty groups in one graph, more than forty rows on a second graph, two variables with the
  same name, long names fitting their space and staying different (one and two group columns), the headings and legend,
  the axes of constant groups, small numbers in the table, and the histogram counts and curve (scipy), also for narrow
  groups beside a distant one.
- Tick labels and X titles: `the_tick_labels_of_huge_numbers_with_a_small_spread_have_room_*` (123456789 +/- 30, per
  variable and in Separate Graphs) and `the_units_stay_in_the_x_title_of_a_narrow_panel_when_the_name_is_long`.
- Cells: unit test in `crates/core/src/analysis/summary/arrange.rs` (readable numbers at any size, exponent form).
  Shortened names: unit tests in `summary/labels.rs`, against the font's own character widths.
- Drawn texts: `crates/plot/tests/it/graph_summary.rs` measures Chinese names and rows of capitals with the machine's
  fonts, and looks for names with `%(1)` and `\l(2)` in the drawn graph.
- Save and open: `crates/io/tests/it/graph_summary_save.rs` (names, labels, links, table and curves read the same).
- Window: `crates/app/src/app/ui_tests/graph_summary_arrangements.rs` chooses each arrangement in the drop-down, ticks the
  group column, presses OK and checks the graphs; undo removes them in one step.
- Command line: `crates/cli/tests/it/analyze.rs`: `graphsummary_arrangements_make_their_graphs_from_the_command_line` and
  the changed `graphsummary_runs_from_the_command_line` (its old expectation was that per-group is refused).
- MCP: a parity case for all-in-one in `crates/mcp/tests/it/analyze_bridge.rs`.
- Pictures: `argos export` of 2 by 3 for all three arrangements, 30 groups, long names, narrow groups beside a distant one,
  small numbers, a constant group, and Chinese names.

## What it does now

- Subsets: one per variable and group. Table: Origin's columns, rows in table order. The report table names each row
  "variable group" and has the same numbers.
- Per Variable: a graph per variable, a row per group. Per Group: a graph per group, a row per variable. All in One: one
  graph, a row per subset. At most 40 rows per graph; more rows continue on "(2)", "(3)" graphs, each with its own table.
- Each row: label above each panel, histogram with normal curve, box chart with outliers and mean square, interval plot
  (mean blue, median red, estimates named, end caps). Headings "Distribution", "Detect Outliers", "95% CI", and a
  legend of mean and median under the last heading. X title and tick labels under the last row of each variable.
- Rows of one variable share the X scale of their column (layer link to the variable's first row with panels, by variable
  index); a "(2)" graph has its own.
- Long names: the variable is cut first, then the group column, the group's value last; rows never look the same.
- A constant group has its label and its table row; no axes are drawn in its place.

## Left

- Origin's median interval formula (not printed): Argos draws the exact binomial interval. The SD and mean intervals are
  known and match the printed rows.
- Origin's box chart whisker and outlier rule: Argos uses Tukey's 1.5 interquartile ranges, our choice.
- The table under the panels is a text table, not Origin's table object; marks, colours, fonts and page geometry are
  Argos's own.
- Separate Graphs replaces `%(1)` in a column's name or a group's value by a plot's name on the graph (older than this
  task; the new arrangements do not).
- A group with fewer than two numbers is not a subset and has no row (as in the report table; a note says so).
