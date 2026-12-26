# T801: Reduce by Group

**Status:** done 2026-12-24.
**Size:** M.

## Goal

Origin's Worksheet > Reduce by Group (`reducexy`): divide the points of a curve into groups and make one point of each.

## Origin facts

From OriginLab's pages, not run in Origin:

- docs.originlab.com/x-function/ref/reducexy: the options, Auto of the X increment `(end - start) / n * 5`, and pictures.
- docs.originlab.com/tutorials/data-reduction: the menu item, the number of output points, the columns at the end of the
  sheet.

The numbers read off the pictures:

- 16 times with an increment of 1 hour from 1:00. Source X gives 2.5, 6, 8.5, 11, 14, 16, 0. Binning X gives 2, 5.5, 8.5, 11,
  13.5, 15, 16. The X values are 1:00 to 7:00.
- `Convolution.dat`, X 1 to 239 in 50 groups, First X: 1, 6, 11, 16, 21, 25, 30, 35, 40, 44, 49. The Y of two groups
  (0.86386 and 1.9872) is the average of the printed input rows, though the text of the page speaks of the minimum.
- `Magnetization.dat`, 1819 points, X 0 to 3299.3, increment 3: 1100 output points in the window, and fewer rows in the
  sheet, because empty ranges have none.

## What it does now

- The four ways to make groups: Every N Points, By Number of Groups, By X Increment, By Reference Column(s).
- Source X or Binning X, X Start and X End, nine ways to merge X and ten to merge Y.
- The window (both menus) shows the number of input and output points before the run, and has a preview. With date-time X
  the increment is typed as a time (`1 hour`) and X Start and X End as dates.
- `ReducedX1`, `ReducedY1` and the reference values go to the end of the input sheet. Recalculate follows the X, the Y and
  the reference columns, in projects and analysis templates.
- `argos analyze reduce-group`, and `reduce_group` in MCP.
- The preview of tools that write an X and Y pair at the end of the input sheet (Reduce Duplicate X Data too) shows that
  pair. Before, it drew the new X column against the old X.

The rules are in `docs/spec/analysis-tools.md`, section 12.4.

## How it was checked

- `crates/calc/tests/it/reducegroup_reference.rs`: the printed numbers above, and six data sets in seven settings against
  pandas and exact fractions (`tools/reducegroup-ref.py`).
- `crates/core/src/analysis/reducegroup.rs`: columns, comments, reference values, recalculation, templates, date formats.
- `crates/cli/tests/it/analyze_manip.rs` and `crates/mcp/tests/it/analyze_bridge.rs`: the printed example from the command line,
  refusals, MCP equal to the command line, dates and times listed as texts in MCP.
- `crates/app/src/app/ui_tests/reduce_by_group.rs`: the printed example, a reference column with Auto recalculation and the
  number of groups and a run on a part of the rows, by clicking the window.

## What is left

- Not measured in Origin: the start and the order of the X ranges when X falls (Argos starts at the smallest X and goes up),
  X that is not in order (the page does not allow it, Argos takes it), Auto of N and of the number of groups, the Y of an
  empty range except the one printed, ties, the SD of a single point, RMS, the order of the reference groups, the look of
  the group information. The list is in the spec.
- The output place cannot be chosen. It is the end of the input sheet, as in Origin's default.
- The numbers of points and the Auto values in the window are those of the first input column, in the rows the window uses.
- A project saved as `.opj` or `.opju` keeps the result columns; the settings of the run are kept in `.argos`.
