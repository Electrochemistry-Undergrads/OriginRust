# T192: Matrix books, heat maps, contour plots and `argos matrix` (B14)

Renumbered from T179 on 2026-11-20: T179 is the legend Copy Format brief. Commits and board posts
before that call this work T179.

**Status:** slices 1 to 4 done 2026-11-19; slice 5 (Matrix > Statistics, selection and copy) done 2026-12-31 (Claude Windows "obj-align"). It ports the matrix branch of the
offline session originrust-3a (`worktree-agent-a79f85b1afb5f0034`, commits 7994c3b3..8c21175b,
2026-11-12, never merged) onto current main, with the original authorship kept. Its behaviour was
measured on Origin 2016 (`docs/spec/matrices.md`, fixtures in `crates/core/tests/data/origin_matrix.json`).
**Size:** L. **Source:** greyed inventory package B14.
**Spec:** `docs/spec/matrices.md`; `docs/spec/project-file-format.md` (matrix members).

## Done in slice 1

- Core: `Window::Matrix(MatrixBook)` with sheets of Z values and their X/Y ranges, operations
  (`MatrixOp`: set values, transpose, flip, rotate, expand, shrink, statistics), worksheet <-> matrix
  conversions (`matrix_convert`) and XYZ gridding of regular data. Every `Window` match now has a
  matrix arm: rename, append, duplicate, extract, templates, window files (none), MCP context.
- Files: `.argos` stores matrix sheets as `data/m<id>.f64` members. `.opj` leaves matrices out with a note.
- Plot: `Layer::field` (`FieldPlot`) draws contour colour fill, contour lines with labels or heat-map
  cells with a colour scale, from a matrix sheet or XYZ columns. Scattered XYZ data is triangulated for
  contours. The goldens were regenerated for main's newer default page size: fills, texts and element
  counts are unchanged, and only the geometry scales.
- CLI: `argos matrix new|convert|set|transform|to-sheet|stats|plot`, with the arguments now in
  `argos_ops::args`. `argos info` lists matrix books. The old `--first-column` of `matrix convert` is
  `--coords-in-first-column`, because the import options now own `--first-column`.

## Done in slice 2 (2026-11-19)

- The app: `crates/app/src/matrix_view.rs` draws the matrix window. It has a grid of the active sheet,
  editing on double click (one undo step) and sheet tabs. File > New > Matrix... and the Standard
  toolbar's New Matrix make a book. See matrices spec 7a. Test: `app/ui_tests/matrix_window.rs`.

## Done in slice 3 (2026-11-19)

- The matrix menu bar (`WindowKind::Matrix`) with the Matrix menu and Plot > Contour/Heat Map, and
  the same three plot items in the workbook Plot menu for X, Y and Z columns. See matrices spec 7b.
  The windows are in `dialogs/matrix_ops.rs`. Test:
  `matrix_window::the_matrix_menu_transforms_sets_values_converts_and_plots_the_active_sheet`.

## Done in slice 4 (2026-11-19)

- Worksheet > Convert to Matrix > Direct and XYZ Gridding (matrices spec 7c). Test:
  `matrix_window::worksheet_convert_to_matrix_direct_and_xyz_gridding_make_matrix_books`.

## Numbers against Origin (2026-12-22)

- `matrix_shrink`, `matrix_w2m`, `matrix_m2w`, `matrix_reversed`, `matrix_expand` (core) and `matrix_contour`
  (plot) match Origin. `matrix_grid` matches for the thin plate spline; 30 Sparse, Shepard and Renka-Cline
  cases (T789), the TPS rounding residual (most of it at coordinates away from 0) and one w2m label row without
  data are listed as known.
- Changed: `mexpand` is a three-point parabola, not bilinear (spec 4a); `w2m` tolerance, equal and missing
  coordinates follow Origin (spec 5); the TPS smoothing weight follows the points (spec 5).
- Changed (2026-12-23): `trim` keeps the ranges of all coordinates, trailing empty sheet rows are not data, a
  matrix with no coordinates of its own takes `lr`, `xy` without `xlabel` or `ycol` gives the range 1 to 10, and
  the TPS counts a missing Z as 0 (spec 5). Not reproduced: TPS with a missing X or Y (T789).

## Done in slice 5 (2026-12-31)

- Matrix > Statistics writes Origin's mstats (N, Missing, Mean, SD, Minimum, Maximum, Sum) to the Results Log
  (test `matrix_window::matrix_menu_statistics_writes_the_seven_numbers_to_the_results_log`).
- Selection and copy in the matrix window: click, Shift+click, drag, column, row and corner clicks, Ctrl+C and
  Edit > Copy (spec 7d; tests `matrix_window::a_click_*`, `a_drag_*`, `a_double_click_*`, `copy_with_no_selection_*`,
  and the unit test `matrix_view::tests::a_copied_block_*`).

## Left (next slices)

- X/Y coordinate headers, the conversion options windows, Gray Scale Map, and polar and ternary contours.
- Convert to Matrix in the Worksheet menu, profiles, image windows and 2D FFT.
- Writing matrices to `.opj`.
