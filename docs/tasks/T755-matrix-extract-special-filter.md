# T755: Special Filter of a matrix; Convert to Matrix > Extract stays grey (B14 slice)

**Status:** Special Filter done 2026-12-22, from Origin's documentation, **not measured**. Extract is **not
built**: nothing in Origin's documentation was found to describe it (below), so the entry stays grey.
**Size:** S. **Source:** greyed inventory package B14 (Worksheet and Analysis menus).
**Spec:** `docs/spec/matrices.md` 7m.

## Done: Analysis > Mathematics > Special Filter...

- Origin's `specialflt2`: five supplied 3 x 3 filters (average, horizontal and vertical Prewitt and Sobel) and
  three paddings, for the active matrix. It is a matrix tool, as PLAN.md supposed: the documentation has the
  user make and activate a matrix first. In a workbook or graph the item is disabled, as Inverse is.
- `argos_core::matrix_filter`, a window in `dialogs/matrix_ops.rs`, and `argos matrix filter`.
- Tests: `matrix_filter::tests` (numbers from scipy's `ndimage.correlate`, two by hand),
  `matrix_special_filter` (the menu, the window, undo) and
  `filter_writes_a_new_matrix_or_replaces_the_values` (command line).

**Argos's choices** (the pages do not say, or could not be read whole): the average is divided by 9 and the edge
filters are not divided; zero padding is the default; a missing cell under the filter gives a missing cell; the
result keeps the ranges and labels; the names of the new book and sheet.

## Not built: Worksheet > Convert to Matrix > Extract

Searched on OriginLab's site 2026-12-22 (the search tool only; the pages themselves were not reachable): the menu
path "Convert to Matrix: Extract", the X-Functions for Gridding and for Worksheet, the pages on converting a
worksheet to a matrix, the matrix chapter of the older manual, and the worksheet extraction functions.

- The documented entries of the submenu are Direct (`w2m`), **Expand** (`wexpand2m`), XYZ Gridding and XYZ Log
  Gridding, and in older manuals Expand Columns, 2D Binning and Regular, Sparse and Random XYZ. No page found
  names Extract.
- The gridding list has no function that extracts. `wextract` and `wxt` extract worksheet rows by a condition
  into a worksheet, and none of their descriptions found mentions a matrix or this submenu.
- In Argos the word comes from the first menu table (2026-11-12), without a source. It may be a misreading of
  Expand, the documented entry that Argos's submenu lacks. That is a guess; one look at Origin's menu settles it.

## Left

- Look at Origin's Worksheet > Convert to Matrix submenu. If Extract is Expand, build `wexpand2m`, which is
  documented: `expand`, the number of worksheet rows or columns that hold one matrix row or column (default 1),
  and `order`, rows (default) or columns.
- Measure Special Filter in Origin: the average's divisor, the default padding, missing cells, the ranges and
  names of the output, Map Padding at the border, and the sign of the Prewitt and Sobel results (both inferred).
- The matrix window lays out every column in each frame, so a 2000 x 2000 matrix draws slowly (older than this task;
  a task of its own).
- Custom Filter (`filter2`), documented beside Special Filter, is not in Argos's menu.
