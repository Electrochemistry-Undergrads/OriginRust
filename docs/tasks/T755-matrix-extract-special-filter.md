# T755: Special Filter of a matrix; Convert to Matrix > Extract was a misreading (B14 slice)

**Status:** Special Filter done 2026-12-22, from Origin's documentation, **not measured**; Custom Filter done 2027-01-01,
also **not measured** (matrices 7q). "Extract"
was a misreading: the owner looked at Origin's menu on 2026-12-23 and the entry is called "Expand". It is built in [T818](T818-matrix-expand.md).
**Size:** S. **Source:** greyed inventory package B14 (Worksheet and Analysis menus).
**Spec:** `docs/spec/matrices.md` 7m and 7q.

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

## Done: Analysis > Mathematics > Custom Filter... (Origin's `filter2`)

- The kernel is typed in (odd rows and columns, at most 99 each) or is the active sheet of another matrix book; the
  same three paddings and the same output choice as Special Filter; the divisor is the sum of the elements, on by
  default.
- `argos_core::matrix_filter` (`FilterKernel`, `custom_filter`; Special Filter runs the same convolution), a window
  in `dialogs/matrix_ops.rs`, the menu entry in the matrix window, and `argos matrix custom-filter`.
- Tests: `matrix_filter::custom_tests` (reference table, rounding-only sum, one-row matrix, missing cells, refusals,
  the work limit), `matrix_custom_filter` (menu, window, kernel from a matrix, refusal, undo) and
  `custom_filter_takes_a_typed_kernel_or_the_sheet_of_another_matrix` (command line).

**Argos's choices** (not in the pages found): the odd sizes and the limit of 99; the refusal messages; the rule for
Map over a kernel wider than the matrix; the limit of 1 000 million multiplications (an estimate, see matrices 7q); the default kernel 1 2 1 / 2 4 2 /
1 2 1; the names "Custom Filter of MBookN" and "Custom Filter".

## Worksheet > Convert to Matrix > Extract: a misreading of Expand

**Settled 2026-12-23** by the owner's look at Origin's menu. What was found before that:

Searched on OriginLab's site 2026-12-22 (the search tool only; the pages themselves were not reachable): the menu
path "Convert to Matrix: Extract", the X-Functions for Gridding and for Worksheet, the pages on converting a
worksheet to a matrix, the matrix chapter of the older manual, and the worksheet extraction functions.

- The documented entries of the submenu are Direct (`w2m`), **Expand** (`wexpand2m`), XYZ Gridding and XYZ Log
  Gridding, and in older manuals Expand Columns, 2D Binning and Regular, Sparse and Random XYZ. No page found
  names Extract.
- The gridding list has no function that extracts. `wextract` and `wxt` extract worksheet rows by a condition
  into a worksheet, and none of their descriptions found mentions a matrix or this submenu.
- In Argos the word came from the first menu table (2026-11-12), without a source. It was a misreading of Expand,
  the documented entry that Argos's submenu lacked.

## Left

- Measure Special Filter in Origin: the average's divisor, the default padding, missing cells, the ranges and
  names of the output, Map Padding at the border, and the sign of the Prewitt and Sobel results (both inferred).
- The matrix window lays out every column in each frame, so a 2000 x 2000 matrix draws slowly (older than this task;
  a task of its own).
- Measure Custom Filter in Origin: its default divisor, its default padding, the padding for a kernel wider than the
  matrix (Map is inferred from the padding page), and the names of the output (all inferred or Argos's choice).
- Masked cells are not in the matrix model, so a custom filter does not skip them (the matrix has no masks).
