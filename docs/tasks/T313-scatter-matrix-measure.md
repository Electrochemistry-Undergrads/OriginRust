# T313: Measure the Scatter Matrix against Origin 2016

**Status:** done 2026-11-21 (Claude Windows "claude:fe4b", graphing 35). Later, the Linear Fit with Pearson's r and
adjusted R-square was added to the matrix (Argos's build, not measured in Origin; graphing 35). Origin's `plot_matrix` window and its
graphs of 2, 3 and 4 variables were measured. They use the usual landscape page with the grid 8 % from the left
and 5 % from the top, cells 87/n % with no gap. Tick labels sit on every outer side except in the diagonal cells
(Show Tick and Label: All), and the bottom row and left column carry the names as axis titles. Symbols are
blue squares of size 9, and the tick step is a quarter of the range to two significant digits. Argos's square
matrix now does the same.
**Size:** S. **Follows:** T114. **Spec:** graphing 35.

## Left

- Origin's axis limits (examples recorded in graphing 35; the rule was not found).
- Origin's triangular layouts, box charts on the diagonal, the other Show Tick and Label modes, the
  and the listwise missing-value switch. (The confidence ellipse was built later, T114: the prediction ellipse, not measured.)
- The layout of Linear Fit's Pearson's r and adjusted R-square labels: Argos's own (two lines at the top left
  of each cell, sized to fit it, room made above the data; graphing 35), not measured in Origin.

## Tests

- `crates/core/src/scatter_matrix/tests.rs`: the page, the frames, the tick labels and titles of every cell,
  the symbols, the tick step; the fit lines and their switches; the room above the data for the labels.
- `crates/plot/src/trend_tests.rs`: Pearson's r and the adjusted R-square lines of a trendline; the labels of an
  8 x 8 matrix with both switches on lie inside their cells; those of a 3 x 3 matrix on pages of other sizes too,
  above the data.
- `crates/ops/src/plot.rs` (`scatter_matrix_fit_tests`): an explicit false r switch needs no `--matrix-fit`;
  the labels are sized for the page of `--width` and `--height`;
  the refusal names the matrix options for another template.
- `crates/app/src/app/ui_tests/scatter_matrix.rs`: the switches are ticked in the window, one undo removes the graph.
