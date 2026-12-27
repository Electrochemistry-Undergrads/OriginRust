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

- **Statistics:** the cell comparisons (Dunnett's included) and Holm blocks of a two-way repeated measures ANOVA (the
  comparisons of its factors use the measured pooled error term, statistics.md 15.4; its Dunnett is measured for A
  and B but not built); the window ranges of the significance level.
- **Fitting:** the NLFit window's 1 Iteration button after a change of values, bounds, settings or data; the
  FV and Deming methods and the correlation of X and Y errors are built from OriginLab's help (T832), not measured against Origin.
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

- Worksheet functions (T785 and T809 are done and compared, 2026-12-25): known cases in `expr_math`, `expr_stats`,
  `expr_logic` and `expr_strings`. The format codes of `expr_text` are built (T810).

## Not caused by a comparison, seen on the way

- One-way ANOVA of data with a spread above about 1e154: the squares overflow, both sums of squares become 0 and every pair counts as
  significant (`sums_of_squares` in `crates/calc/src/anova.rs`, found with T833). Dividing by the largest deviation first would do.
- Settings that Argos has but the `.opj` export does not write: folder comments (User Tree), layout pages.
