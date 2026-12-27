# Open points of the comparisons with Origin (2026-12-24)

What the comparison runs merged with the branch `origin-pool` left unmeasured, unexplained or unbuilt. Origin's
rules that were found are in the specs, and every number is in `tools/origin-ref/cases/` (a case with a `known`
entry is a difference that is understood or recorded, not a failure). Take one line at a time; update the spec
section of its area and delete the line here when it is done.

## Being compared now

Claimed 2026-12-26 (session with Origin on the Windows computer, branches `claude/orig-*`): what these built tasks have
not measured in Origin. The rest of a task (its "left" part) is free for others.

T02, T04, T07, T13, T22, T23, T28, T32, T33, T34, T37, T39, T40, T41, T43, T44, T48, T49, T50, T51, T57, T58, T59,
T60, T62, T63, T65, T66, T67, T72, T74, T76, T77, T80, T85, T89, T90, T91, T93, T95, T97, T99, T100, T105, T107, T113,
T119, T120, T121, T123, T124, T125, T128, T129, T130, T131, T132, T134, T135, T137, T147, T148, T149, T150, T152,
T153, T154, T155, T156, T157, T158, T159, T160, T161, T162, T163, T164, T165, T166, T167, T168, T169, T170, T171,
T172, T173, T174, T175, T176, T178, T179, T183, T186, T189, T190, T194, T196, T200, T202, T205, T207, T208, T210,
T211, T213, T214, T216, T218, T220, T221, T224, T228, T232, T233, T234, T239, T241, T242, T244, T245, T247, T249,
T252, T260, T265, T267, T270, T271, T318, T333, T369, T373, T375, T379, T381, T383, T392, T396, T400, T402, T403,
T404, T407, T412, T413, T414, T417, T418, T420, T422, T423, T432, T434, T441, T449, T534, T595, T598, T599, T600,
T665, T668, T669, T671, T747, T749, T750, T751, T752, T753, T754, T755, T756, T758, T760, T761, T762, T764, T765,
T776, T778, T780, T781, T782, T784, T786, T787, T788, T790, T791, T799, T800, T801, T804, T806, T807, T811, T816,
T819, T820, T821, T823, T825, T826, T833.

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
