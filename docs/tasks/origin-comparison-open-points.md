# Open points of the comparisons with Origin (2026-12-24)

What the comparison runs merged with the branch `origin-pool` left unmeasured, unexplained or unbuilt. Origin's
rules that were found are in the specs, and every number is in `tools/origin-ref/cases/` (a case with a `known`
entry is a difference that is understood or recorded, not a failure). Take one line at a time; update the spec
section of its area and delete the line here when it is done.

## Rules not found

- **Fisher's exact test, two-sided p:** how Origin counts tables that mirror the observed one. Its values are
  not exact sums either (up to 3.7e-9 off, statistics.md 15.2). The two-sided p of Argos is the exact one.
- **Automatic range of XYAM vector plots,** the step of a cumulative plot at the default margin, and the step of
  a single histogram.
- **Labels of a colour scale:** rounding of short decimals differs for about 7 % of the data tried (graphing 27).
- **Automatic ranges of several curves:** Origin seems to add the margin for each plot before it joins the ranges,
  Argos after; a sweep is needed because this touches every graph.
- **Peak search** on noisy, flat or tied tops; how both baseline functions treat blank cells.
- **Thin plate spline** with a missing X or Y (T789).
- **`date()` and `time()`** over a column in arithmetic before a column (3 known cases).
- **Names of factor levels:** the repeated measures ANOVA of Origin matches levels without regard to case (`ctrl` =
  `Ctrl`) and keeps a trailing space as a difference; Argos does the opposite in both (statistics.md 15.4). Compare
  the other tests that take a factor column before changing it.

## Not measured

- **Statistics:** Dunnett (with four or more levels Origin itself is less exact than Argos) and the other comparisons of a two-way repeated measures ANOVA (the pooled error term is
  measured, statistics.md 15.4); the window ranges of the significance level.
- **Fitting:** the NLFit window's 1 Iteration button after a change of values, bounds, settings or data; the
  FV and Deming methods and the correlation of X and Y errors are not built.
- **Worksheet:** the Format Cells window of label cells; "Running on" without Float; editing a cell of the Filter
  row; `w2m` coordinates from label rows; XYZ conversion to a matrix with filtered rows.
- **Import:** other importers than ASCII and Excel in Re-Import; Load and Save As of the filter Edit window, and that
  window for filters other than ASCII (Argos offers the ASCII one only).
- **Printing:** the Options window, column and row ranges, Selection, what Header prints, and layout pages. A text too
  wide for its column prints as `####` in Origin; Argos prints a part and "…" (graphing 19.8).
- **Layout page:** ellipses, lines and arrows under Rotate Page; printer page options; modes and themes.
- **Graphs:** 3D vectors with a missing end; Layer Management's Add Extra Layer(s) and Common Scale; placement and properties
  of the bubble scale; text backgrounds of labels (Fill and Line).
- **Independent checks of T748** that still have no Origin run: see its [brief](T748-independent-maths-check.md).

## Reference numbers that wait for a build

- **T802** IIR filters: `cases/dfilter.json`. The order of a band filter is the total number of poles in Origin.
- **T808, T809, T810** worksheet functions (T785 is done and compared, 2026-12-25): known cases in `expr_math`, `expr_stats`, `expr_logic`, `expr_strings`
  and `expr_text`.
- **T789** gridding: `xyz_sparse`, `xyz_shep` and `xyz_renka` in `cases/matrix_grid.json`.

## Not caused by a comparison, seen on the way

- Cox regression with 10,000 rows and 5 covariates takes over 40 seconds (probably `km_before` in
  `crates/calc/src/cox.rs`; not profiled).
- `copy_cell` in `crates/core/src/clipboard.rs` writes `--` for an empty cell of a Text & Numeric column, which the
  sheet shows blank.
- Settings that Argos has but the `.opj` export does not write: folder comments (User Tree), layout pages.
