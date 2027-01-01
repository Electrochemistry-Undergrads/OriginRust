# Matrices, heat maps and contour plots

**Summary.** A matrix window holds one or more matrix sheets; a matrix sheet is a grid of numbers
(`rows` x `cols`) whose first and last column are mapped onto an X range and whose first and last row
are mapped onto a Y range. This document says how Argos models matrices, which operations it offers and
what Origin 2016 does for each of them (measured with `tools/origin-ref/matrix-gen-*.py`, results in
`crates/core/tests/data/origin_matrix.json`), and how heat maps and contour plots are built and drawn
(measured on pictures Origin 2016 exported of the same matrices). Everything here is our own wording of
black-box observations; no Origin code, template or help text was used. Stage 1 covers the model, the
operations, the plots and the command line; the desktop window, menus and dialogs (stage 2) and the `.opj`
format (stage 3) are not done.

Origin names, for reference: windows are "matrix books" (`MBook1`) of "matrix sheets" (`MSheet1`); the
X-Functions used are `mdim`, `msetvalue`, `mtranspose`, `mflip`, `mrotate90`, `mexpand`, `mshrink`, `mstats`,
`w2m`, `m2w` and `xyz_regular`; the plots are made with `worksheet -p 226 <template>` (templates `contour`,
`contline`, `HeatMap`).

## 1. Model (`crates/core/src/matrix.rs`)

- `Window::Matrix(MatrixBook)`: `id`, `name` (short name, `MBook<n>`, unique among all windows), `long_name`,
  `sheets`, `active_sheet`.
- `MatrixSheet`: `name`, `data_id`, `rows`, `cols`, `x_from`, `x_to`, `y_from`, `y_to`, and three labels
  `x`, `y`, `z` with `long_name`, `units` and `comments` each (the Z label describes the cell values), and the
  numbers row by row (`NaN` is a missing value).
- Coordinates: column `j` (0-based) has X = `x_from + j * (x_to - x_from) / (cols - 1)`, row `i` has
  Y = `y_from + i * (y_to - y_from) / (rows - 1)`; with a single column or row the coordinate is the first
  value. Row 0 is the row of `y_from`, whichever of `y_from` and `y_to` is larger. Ranges may be reversed.
  Both ends are finite numbers: the window and `argos matrix` refuse others, as a project file with one cannot be opened.
  (Measured: a 4 x 3 matrix with X 10 to 40 and Y 1 to 3 has column X values 10, 20, 30, 40 and row Y values
  1, 2, 3; a reversed range 5 to -5 gives 5, 0, -5.)
- A new matrix sheet is 32 x 32, all missing, with X and Y both 1 to 10 whatever the number of columns and rows
  (measured: the 32 X values run 1, 1.29, ... 10). Changing the size (`mdim`) keeps the ranges, so the spacing
  changes; cells that exist before and after keep their values by row and column, new ones are missing
  (measured in Origin 2016 on 2026-12-02, `re-workspace/scratch/mdim/p1`, local only: a 3 x 4 matrix of
  `i*10+j` resized to 2 x 6 kept 23 and 24 in row 2, columns 5 and 6 missing; then 4 x 3 read 11, 12, 13 and
  21 in its first rows, so the data is not reshaped). The ranges can be set with the size.
- `data_id` is an identifier shared with window and column ids, never reused; it names the sheet's member in
  the project file.
- Operations are `MatrixOp` values applied with `Project::apply_matrix_op`, so a `Document::edit` makes each one
  one labelled undo step ("Set Matrix Values", "Transpose Matrix", ...) exactly as for workbooks. A failing
  operation changes nothing.

## 2. Project file

See `project-file-format.md`: matrix windows appear in `project.json` as `{"type": "matrix", ...}` and the
numbers of each sheet are the member `data/m<data_id>.f64` (rows * cols little-endian doubles, row by row).
Files without matrices are unchanged and read as before. A heat map or contour plot is a `field` object of a
graph layer (section 6) and refers to its matrix by window id and sheet number, or to three column ids.

## 3. Set Matrix Values

`MatrixSheet::set_values(formula)` evaluates one expression (the language of `expression-language.md`) for
every cell with the variables `i` (row, from 1), `j` (column, from 1), `x` and `y` (the coordinates of the
cell). A result that is not a finite number is stored as missing. Checked against Origin for `i*100+j`,
`x*1000+y`, `sin(x/10)*cos(y)+ln(i+j)`, `i^2 - j^0.5 + mod(i*j,3)`, a conditional with `&&` and `?:`, and a
formula that gives `0/0` (a missing value, as in Origin). Differences to Origin's formula language, which is
LabTalk: `if(c,a,b)` and `iff` do not exist in Origin's matrix formulas (the conditional is `c ? a : b`; Argos
also has `ifelse` and `if`); Origin's `mat(1)[i,j]`, `Cell(i,j)`, `wks.ncols` and the like are not available (a
formula cannot read other cells in stage 1); the variable `z` is not the cell's old value in Origin either (it
was measured as 0).

## 4. Structure operations (checked cell by cell and coordinate by coordinate against Origin)

For a matrix with `rows` x `cols`:

| Operation | Result |
|---|---|
| Transpose | `cols` rows x `rows` columns, `new[c][r] = old[r][c]`; the new X range is the old Y range and the new Y range is the old X range (labels swap too) |
| Flip horizontal / vertical | the data are mirrored; the coordinates stay, so every value moves to another coordinate. With "flip coordinates" the X (horizontal) or Y (vertical) range is reversed too, so every value keeps its coordinate |
| Rotate 90 clockwise | `new[r][c] = old[rows-1-c][r]`, size `cols` x `rows`; new X range = old Y range reversed (`y_to` to `y_from`), new Y range = old X range |
| Rotate 90 counter-clockwise | `new[r][c] = old[c][cols-1-r]`; new X range = old Y range, new Y range = old X range reversed |
| Rotate 180 | both axes mirrored; both ranges reversed (the coordinates travel with the values) |
| Expand by `fc` x `fr` (Origin's default 2 x 2) | `cols * fc` columns and `rows * fr` rows; the first and last column and row stay where they are (the ranges do not change); new values by the three-point parabola of section 4a, not bilinear interpolation |
| Shrink by `fc` x `fr` (default 2 x 2) | `ceil(cols / fc)` columns and `ceil(rows / fr)` rows; every block of `fc` x `fr` cells becomes its mean, blocks cut short at the edge average the cells they have; ranges unchanged. A missing cell counts as 0 and the block is still divided by all its cells; a block of only missing cells is missing (measured T703: `--, 12, 21, --` gives 8.25, an edge block `--, 25` 12.5, a 3 x 3 block with one gap 176/9) |
| Statistics (`mstats`) | `n` (cells holding a number), `missing`, `mean`, `sd` (sample, n - 1), `min`, `max`, `sum`; measured with two missing cells |

Matrix > Statistics (T192) runs `mstats` on the active sheet and writes the seven numbers to the Results Log as
`N`, `Missing`, `Mean`, `SD`, `Minimum`, `Maximum`, `Sum`, with `--` for a number that is not defined. Origin's tool
has a dialog; that Argos writes the log instead is Argos's choice (not measured).

### 4a. Expand (`mexpand`), measured 2026-12-22

Until this date Argos interpolated bilinearly, which Origin does not do (an impulse comes out with negative
lobes). Along one direction with `n` old and `N` new values, new value `k` lies at `t = at * (n - 1)`,
`at` being `k / (N - 1)`. With `n >= 3` the result is the parabola through old values `c - 1`, `c`, `c + 1`
at `t`, where `c` is `t` rounded (halfway up) and kept within `1 .. n - 2`; with `n = 2` it is linear, with
`n = 1` constant. Two directions are the product of the two weights. A missing value anywhere among the nine
(four, two, three) makes the result missing, also where its weight is 0.

Where a new position lies exactly halfway between two old ones, rounding errors decide: Origin computes `at`
for a column as `k * (1 / (N - 1))` and for a row by adding `1 / (N - 1)` up `k` times. These two expressions
reproduce the side taken at all 48 halfway columns and all 48 halfway rows of 15 pairs of size and factor
(candidates of the other kind reproduce 29 or fewer of the rows). The whole rule reproduces the 50 cases of
`cases/matrix_expand.json` (24 of them, from 16 books, made after it was found) and the 8 expand cases of
`cases/matrix_reversed.json`, to 1e-12.

## 5. Worksheet and matrix conversions (`matrix_convert.rs`)

### Worksheet to matrix (Origin's `w2m`, Convert to Matrix > Direct)

Origin's defaults: no coordinates (`xy` = none), trim missing rows and columns (`trim` = 1), tolerance 5 for
even spacing (`tol`), no linear fit (`lr` = 0). Measured results:

- No coordinates (`xy` = none): sheet column `c` becomes matrix column `c`, sheet row `r` becomes matrix row
  `r`; X is 1..cols and Y is 1..rows. A short column is padded with missing cells.
- Rows at the end of the sheet that hold nothing in any column (coordinate columns included) are not part of the
  data: they make no matrix rows, with `trim` or without. A row that has only its coordinate is a row.
- With `trim`, rows and columns that hold no number at all are left out, but **the ranges come from all the
  coordinates**, also those of the rows and columns left out (measured 2026-12-23: empty first, last, both, middle
  and two end columns and rows; a matrix of 4 columns whose last is empty has 3 columns at X 1, 2.5, 4). The
  evenness check and the linear fit see all coordinates too. When no cell holds a number, nothing is left out.
- X across columns (`xy` = xcol): each data column has an X value, read from the first data row (`xlabel` =
  row1; that row is then not data) or from a label row of the column (`param`: long name, units, comments or a
  user parameter). With "first column holds Y" (`ycol`) the first column holds the Y values (its first cell, in
  the X row, is ignored); without it Y is 1..rows. The matrix X range runs from the first to the last X value
  (reversed ranges are allowed: descending X values give a reversed range). With neither `xlabel` nor `ycol`
  there are no X coordinates and the X range is 1 to 10 (that of a new matrix), whatever the labels of the
  columns; with `ycol` and no `xlabel` the X values are 1, 2, 3, ...
- Y across columns (`xy` = ycol): the same with the roles swapped; sheet column `k` becomes matrix row `k`, and
  the first column (`xcol`) holds the X values.
- Even spacing: the coordinates of a matrix are always evenly spaced, so uneven coordinates are refused when they
  deviate by more than the tolerance. Measured: X values 10, 20, 50 are refused with the default 5 and accepted
  with 50 (range 10 to 50); 10, 20, 30.5 are accepted with 5 (range 10 to 30.5); the linear-fit option does not
  turn uneven values into acceptable ones.
- The tolerance measure (measured T726, raw output in `re-workspace/scratch/t726/`): Origin's deviation is by
  how much the largest step exceeds the mean step, divided by the size of the mean step, in percent and rounded
  to two decimals: `round2(max(step - mean) / |mean| * 100)`, signed, accepted when it is at most the tolerance.
  A step shorter than the mean does not count, and in a descending run the numerically largest step is the
  shortest step down. The threshold was swept (steps of 1 percent, then 0.1 to 0.005 around it) for 13 sets of X
  values in the first data row and one set of Y values in the first column. Origin refused at / accepted at
  (formula before rounding): 0, 1, 2, 3.1: 6.445 / 6.45 (6.4516); 0, 1000, 2000, 3100: 6 / 7 (the measure is
  relative); 0, 1, 2, 2.5, 3.5, 4.5: 11.1 / 11.11 (11.111; the short step, 44 % below the mean, does not count);
  3.1, 2, 1, 0: 3.225 / 3.23 (3.2258, where the absolute deviation would give 6.45); 4.5, 3.5, 2.5, 2, 1, 0:
  44 / 45 (44.4); 0, -1, -2, -3.1: 3 / 4; 10, 9, 8, 6.8: 6.24 / 6.25 (6.25); 0, 1, 2, 3, 4, 5.5: 36.35 / 36.36
  (36.364); 0, 1.2, 2.4, 3.2, 4 and 0, 0.8, 1.6, 2.8, 4: 19 / 20 (20; the second is 20.00000000000002 in
  floating point, which the rounding absorbs); 0 to 8 and 10: 79 / 80 (80). Without the rounding, 0, 1, 2, 3.1,
  the set with the short step, 0 to 5.5 and 0, 0.8, ..., 4 would be refused at tolerances Origin accepts. The same sets with `lr` = 1 have the same
  thresholds: the linear fit does not change the check. Y values in the first column follow the same rule.
- The rest of the check (measured 2026-12-22, `cases/matrix_w2m.json`, 652 cases at that date, the `ho-*` and `ho-m*` sets
  drawn after the rules were found):
  - `tol` must be 0 to 100: `-0.001`, `100.0001` and `100.5` are refused whatever the coordinates.
  - When the steps add up to exactly zero (all equal, or ending where they began) every tolerance accepts:
    `5, 5, 5`, `0, 10, 0` and `1, 2, 1, 2, 1` make matrices; `0.7, 0.1, 0.2, 0.9, 0.7`, whose floating-point
    steps add up to -1.1E-16, is refused at 100.
  - A missing coordinate takes part in the check as Origin's missing number, `-1.23456789E-300`, and a step
    that comes out as that very number (a missing value after a 0) counts as 0. So `0, --, 20` is refused
    below 100 (as `0, 0, 20`), `0, 0, --` is accepted at 0 and `--, 0, 0` only at 100.
  - The range of the matrix runs from the first to the last coordinate. A missing first one gives 1, a missing
    last one 10 (the range of a new matrix): `--, 10, 20` gives 1 to 20, `0, 10, --` gives 0 to 10.
  - With `lr` = 1 the line is fitted with missing coordinates next to 0 (all missing: 1 to 10, no fit). A single
    coordinate **read from the sheet** (the label row or the first column) is refused; a matrix of one column or
    row with no coordinates of its own (`xy` = none, or no `xlabel` and no `ycol`) is accepted.
  - The `cases/matrix_w2m.json` sets `rg-*` hold the measurements of 2026-12-23, and `rgh0` to `rgh39` are 40
    random cases (trim, missing coordinates, `lr`, all layouts) made after the rules were written into Argos.
  - Not copied: with a label row and no data row under it Origin leaves its new matrix's 32 rows, Argos refuses
    (known). Not measured: text in a label row; coordinates from a label row of the columns (`xlabel` other
    than `row1`).
- Linear fit (`lr`, measured T726): the first and last coordinate are placed on the least-squares line through
  all coordinates against their position: X values 0, 1, 2, 3.1 accepted with tolerance 10 give the X range
  -0.02 to 3.07 (columns at -0.02, 1.01, 2.04, 3.07), as Argos computes.
- The Z label of the matrix is taken from the first data column (long name, units).

### XYZ columns on a regular grid (Origin's `xyz_regular`)

The distinct X values and the distinct Y values are sorted; the grid step is the smallest gap between
neighbouring values, so a grid with gaps keeps them (measured: X 0, 1, 3 gives columns at 0, 1, 2, 3, with the
column at 2 missing). The result is independent of the order of the points (x-major, y-major, shuffled and
descending were measured to give the same matrix); rows run from the smallest Y up and columns from the smallest
X. A point missing from the grid leaves a missing cell; two points in one cell are averaged (measured: 110 and -5
give 52.5). Argos refuses points that do not fall on the grid with an error that says the points are scattered
(Origin, given scattered points, makes a grid of its own with a guessed size that has no meaning; this was
measured for one set and is not copied).

Argos's other gridding methods are in section 5b.
Contour plots of scattered points need no matrix (section 6, "From XYZ columns").

### Thin plate spline (Origin's `xyz_tps`), measured 2026-12-22

X and Y are scaled to 0..1 by their own ranges, the spline is `a + b x + c y + sum w_i r_i^2 ln r_i`, and the
weights solve `(K + lambda I) w + P (a, b, c) = z`, `P^T w = 0`. The smoothing weight is **half the square of
the mean distance between the scaled points**, the mean taken over all ordered pairs with each point itself
included. It reproduces the cases of `cases/matrix_grid.json` (5 to 120 points) to 3E-7 absolute, except those
listed as known. Fitting the weight freely to each case leaves the same residuals. Default size 35 x 35 (20 x 20
for Shepard, Renka-Cline and Sparse).

What is left over is rounding inside Origin that we did not identify. It is 1E-7 to 9E-7 for coordinates near
0 (Z within +-10) and **grows with the offset of the coordinates relative to their range** when the smallest and
largest coordinate are not whole numbers: one 9-point set with a range of 1 differs by 1.5E-7 at 0, 6.4E-5 at
100 and 1.0E-3 at 1000, in X or in Y alike (`off0`, `off100`, `off1000`; six such sets measured, the growth is
not monotonic in all of them). Argos gives the same Z at every offset. One set showed no growth: offsets up to
1E6 of the coordinate whose smallest and largest value were whole numbers stayed at 1E-7. Single precision of
the coordinates or of the range ends does not reproduce the residual.

Missing values (measured 2026-12-23): a point with X and Y but no Z **counts with Z = 0** (Origin's missing
number is next to 0), so it is part of the bounding box and of the spline; Argos does the same. Origin's Z for
six sets with missing Z (`noz0` to `noz5`, made after the rule was found, 1 to 5 missing) is bit for bit its Z
for the same sets with 0 written in; four of them are listed as known only for the residual above. A point with a missing X or Y is left out by Argos, but not by Origin,
whose results for such data we did not reproduce (its bounding box is the minimum and maximum of each column on
its own).

## 5b. Gridding of scattered points (T789)

Code: `crates/calc/src/gridding.rs` (the surfaces), `crates/core/src/matrix_grid.rs` (data, grid, options). Every
method works with X and Y scaled to 0..1 by the ranges of the data (for Kriging and Weighted Average Argos's own
assumption). A grid of `cols` x `rows` nodes spans the data (or the X and Y ranges given, which also drop the points
outside; Regular and Sparse without a size only drop the points). Default 20 x 20, thin plate spline 35 x 35. A point
without X, Y or Z is left out (the thin plate spline takes a missing Z as 0).

| Method | What it is | Compared with |
|---|---|---|
| Sparse | A point fills a cell only when it lies exactly on a node; the nodes are made by adding the step again and again. Without a size Argos takes the grid of the data (the regular conversion) | Origin's `xyz_sparse` |
| Renka-Cline | Delaunay triangles; the gradient at a point from a weighted quadratic fit (9 neighbours set the radius); a Clough-Tocher cubic on each triangle; outside, the tangent plane at the nearest point of the border | Origin's `xyz_renka` |
| Shepard | Modified Shepard with quadratic nodal functions and a radius per node; q = 13 and w = 19 neighbours set the radii, the published defaults of `xyz_shep` | Origin's `xyz_shep` |
| Thin plate spline | section 5; the smoothing factor s (default 0.5, 0 goes through the points) puts s d^2 on the diagonal, d the mean distance (OriginLab's `xyz_tps` page) | Origin's `xyz_tps` at s = 0.5; scipy at s = 0 |
| Kriging | Ordinary Kriging, variogram h^lambda (lambda 1, between 0 and 2). Search radius 2, which holds about (2 x 2 x 2)^2 = 64 evenly spread points; in a quarter round the node with fewer than the minimum points (10) it grows until the quarter has them, or all it can give; at most 100 points of a quarter | OriginLab's `interp2` and `ocmath_2d_kriging_scat` pages; numpy (all points in reach) |
| Weighted average | weights 1 / (3 d^2 + 1), d in the unit square, within the radius (2, a distance there); empty without a point | OriginLab's `interp2` page |
| Nearest | the value of the nearest point (not in Origin's gridding list) | - |

- **Compared** with Origin's matrices: the `xyz_sparse`, `xyz_shep`, `xyz_renka` and `xyz_tps` cases of the suite
  `matrix_grid` (`crates/core/tests/it/origin_cases.rs`; no case of the first three is listed as known).
- **Duplicates**: points whose X and Y agree by `|a - b| < 1E-8 |a + b|` become one, with the mean (or median,
  maximum, minimum, sum) of their Z. Argos never joins places further apart than a millionth of the range, so a
  large offset does not merge the data. In a regular conversion the points of one cell are one point. The smoothing
  thin plate spline takes the points as they are.
- **Automatic** (the window's default): the regular conversion when at least half of its cells get a value, else
  Renka-Cline. OriginLab's page "Gridding of Regularly Spaced Data" says Origin itself selects Regular, Sparse or
  Renka-Cline from the data. Argos differs: it never chooses Sparse, so evenly spaced data less than half full are
  gridded by Renka-Cline.
- **No extrapolation outside the boundary** leaves the nodes outside the triangulation of the points empty.
- Points on one line (also a slanted one) are refused by Renka-Cline, Shepard and the thin plate spline.
- The command line refuses an option the chosen method does not use.
- Not measured:
  - Kriging and Weighted Average numbers. For Kriging also the radius unit: `ocmath_2d_kriging_scat` calls it
    "2 * Mean-distance-of-any-two-given-points" and says that a place is then evaluated from about
    `(2 * radius * 2)^2` points. The two do not agree if the mean is over all pairs (the default radius would reach
    every point). Argos follows the number of points: a radius r is `4 r / sqrt(pi n)` in the unit square.
  - For Kriging also the quarters and their borders, whether a quarter with too few points enlarges the radius of
    the other quarters too (Argos: its own only), and the maximum of 100 points.
  - Shepard in Origin's window: OriginLab documents that the window calls NAG's routine (`xyz_shep_nag`: q = 18,
    w = 9, fixed radii). Argos computes `xyz_shep`.
  - The window's default smoothing of the thin plate spline is documented as 0 (`XYZ2Mat`); Argos starts at 0.5.
  - Whether Origin scales X and Y for Kriging and Weighted Average. The published formula has a plain d.
  - How equally distant neighbours count for the radii of Shepard and Renka-Cline, and which diagonal Renka-Cline
    takes on a lattice (the Shepard and Renka-Cline cases use scattered sets only).
  - OriginLab's other weighted-average page gives weights 1/r with a growing radius (not followed).
  - The tolerances of the duplicate and even-step tests in Origin's window; data with a missing X or Y.
- Limits: 20 000 points (thin plate spline and Kriging 3 000), and very large jobs are refused (for Kriging counted
  from the points each node really uses).

**Interpolate Z from XY** (Analysis > Mathematics > XYZ, T789, Origin's `interp2`) reads the same surfaces at the places
of two more columns, X and Y: one value per row of the places, empty where the place has no X or Y. Rows of the points
with a missing X, Y or Z are left out; for the thin plate spline too, unlike the gridding above, which takes a missing
Z as 0. Duplicates are merged as in the gridding, and the smoothing thin plate spline takes the points as they are.
Automatic, Regular and Sparse are refused (no value between their nodes); the window starts with Renka-Cline, the
command line too (`argos analyze interpolate-z FILE --y X,Y,Z,XN,YN [--method ...]`). The result is a new column at
the end of the sheet, one undo step. It is not measured: its numbers were not compared with Origin's `interp2`, and
its Spline method (a smoothing bicubic spline on scattered data) is not in Argos.

### Matrix to worksheet (Origin's `m2w`)

- Direct, no coordinates (default): sheet column `c` is matrix column `c`, same row order.
- Direct with X across columns: the first data row holds the X values and the first column holds the Y values
  (the corner cell is missing); the data follow. With Y across columns the sheet is transposed: the first row
  holds the Y values, the first column the X values (corner missing), and each following row is one X position,
  so sheet column `k` is matrix row `k` (measured).
- XYZ columns: three columns X, Y, Z, one row per cell. Default order "X const first" (X stays while Y runs
  through the rows of that column), or "Y const first". Cells without a number are written as missing rows
  unless "trim" is set (measured).
- Coordinates in a label row (measured T726): with "X Values in" (or "Y Values in") System Parameters, Origin
  writes each coordinate as text into the chosen system Parameters row (P1 to P10) of the data columns; with User
  Defined Parameters into a user parameter row named by the "User Defined Parameter" name (`UserDefined` when
  none is given), which is then shown. The first column, when it holds the other coordinate, gets nothing in that
  row (`[] [10] [20] [30] [40]`). The text has 14 significant digits, ties rounded away from zero, trailing zeros
  dropped, plain from 1E-3 to below 1E14 and for 1E14 itself, otherwise `E` notation: `10`, `0.33333333333333`,
  `3.3333333333333E-8`, `1E-7`, `1E-4`, `1.5E-4`, `0.001`, `33333.333333333`, `100000` (for 99999.99999999999),
  `12345678901235`, `100000000000000`, `1.2345678901235E14` (for 123456789012345), `1E15`. Argos has no system
  Parameters row, so it offers the user parameter rows (by name) and also the long name, units and comments; it
  writes the same text (`format::format_origin_digits` with 14 digits; before T726 it wrote Rust's shortest
  text, such as `0.3333333333333333`).
- Designations (measured T726): every column of the result is Y, except that with Y across columns the first
  column, holding the X values, is X. With X across columns the first column holds the Y values and is a Y column
  as well (Argos made it X before T726).

## 6. Graphs: heat maps and contour plots

A layer may hold a `field` (`FieldPlot` in `core/graph.rs`); such a layer draws the field instead of curves. The
field has a source (`Matrix {window, sheet}` or `Xyz {x, y, z}`), a kind (contour or cells), flags for fill, lines
and labels, a palette, the levels and a colour scale. The templates (`core/template.rs`, `FieldTemplate`) make
the graph of each kind and set Origin's defaults; the numbers below were measured on pictures of Origin 2016
(page 800 x 600 pixels = 6.4 x 4.8 inches at 125 dpi; the page and frame fractions below are fractions of the
page).

### Templates

| Template | Kind | Fill | Lines | Labels | Palette | Major steps x bands | Colour scale |
|---|---|---|---|---|---|---|---|
| `contour` (Origin: Contour - Color Fill) | contour | yes | at the 7 inner major levels, 0.5 pt black, no labels | no | Rainbow | 8 x 5 = 48 bands | yes |
| `contour-lines` (Contour - Lines) | contour | no | at the 9 inner levels (10 steps), with labels | yes | - | 10 x 1 | no |
| `heatmap` (Heat Map) | cells | yes | no | no | Blue-white-red | 5 x 6 = 30 bands | yes |
| `grayscale` (Gray Scale Map, Origin's CONTGRAY; T297) | cells | yes | no | no | Gray (32 levels) | 8 x 6 = 48 bands | yes |

Frame of the first two with a colour scale: left 0.14, top 0.113, width 0.5725, height 0.733 of the page; without
a scale (contour lines): left 0.179, width 0.6835. Axes end exactly at the first and last column and row
(contour), or half a cell beyond them (heat map: each cell is a block centred on its coordinates). Tick labels
of a heat map's X axis are written rotated by 90 degrees. Ticks: the step nearest to a seventh of the range, in
1, 2, 5 times a power of ten (Origin: -3..3 steps 1; 0..4 and 0..3 steps 0.5; Argos's usual rule would give 2 for
-3..3). Tick and title fonts are 10 and 12 pt, smaller than the line graph template.

### Levels

- Range of the scale: a quantum `q` of 1, 2 or 5 times a power of ten is picked from the span of the data (the rule
  of graphing 27c: 1 for spans from 192 to 384, 2 to 896, 5 to 1920, 10 from there, the same in every decade). The
  lowest level is the data minimum rounded down to a multiple of `q`; the highest level is the data maximum rounded up
  to a multiple of `q`, or the maximum itself when it already is one or is below zero, less than `q / 2` under the next
  one and that one is not zero. The quotients are taken without a tolerance, and equal values are first widened by 10 %
  of the value (all zeros give -1 to 1); known disagreements and the sweeps are in graphing 27c.
  Measured on more than twenty data ranges (for example -4.9615..9.9410 gives -5..9.95, 0.1235..0.8765 gives 0.122..0.878,
  13.37..98.76 gives 13.2..98.8, -73.1..12.9 gives -73.2..13, -99123..200456 gives -100000..201000, 0..7.3 stays,
  0.1235..43.12 gives 0..43.2). The user can set both ends instead.
- The range is divided into `major * minor` equal bands; the value of band edge `k` is
  `lo + k * (hi - lo) / n`, and of major level `j` it is `lo + j * (hi - lo) / major`. Float noise is part of
  what Origin shows (a scale from -3.3 to 3.3 has the middle label `-4.441E-16`); the same formulas reproduce it
  (tested).
- Missing cells do not count: the range is that of the numbers present (36 cases, four data ranges with nine
  patterns of missing cells, `crates/plot/tests/data/origin/matrix_contour.json`).
- A value belongs to band `floor((v - lo) / (hi - lo) * n)`, the highest value to the last band. Values outside
  the scale (only possible with levels set by hand) are painted white above and black below for the rainbow
  palette (white both ways for blue-white-red). A filled contour paints these places up to the levels `lo` and
  `hi` exactly, like the bands (`lv_custom`, `lv_nominor`: levels -10..20 and 0..10 of data from about -25 to 31).
- Missing cells of a matrix plot are filled: dark red (127,0,0) on the colour fill contour and the gray scale map,
  royal blue (0,0,160) on the heat map, black on an image; a plot without fill shows nothing there. The colour is
  `ColorMap.Details.MissingColor` of the plot and can be changed (measured on the five templates with one block of
  missing cells, default and set to another colour).
- Labels (colour scale): four significant digits, trailing zeros kept; scientific `d.dddE+nn` when the exponent is
  below -3 or at least 4 (`8.750E-04`, `2.010E+05`, `0.001220`, `9880`, `12.15`, `-4.441E-16`); an exact zero is
  `0.000`. Contour line labels: two significant digits by the same rule (`-3.5`, `4.0`, `-0.51`, `0.98`).

### Colours

The colour of band `k` of `n` is the palette read at `k / (n - 1)`: Rainbow runs linearly through blue (0,0,255),
cyan, green, yellow and red (255,0,0) (measured 48 bands; Origin's channel values are quantised and differ from
the linear ones by at most 6 of 255); blue-white-red runs from (0,0,255) through white (255,255,255) to
(255,0,0) (measured 30 bands, linear to within 2). Gray is a palette of 32 grays, black to white: band `k` of `n`
takes gray `i = min(floor(32 k / (n - 1)), 31)`, whose level is `(i << 3) | (i >> 2)` (the 5-bit value widened to
8 bits; measured exactly on Origin's Gray Scale Map, 48 bands, where the grays cover 2 and 1 bands in turn, and
the two middle grays 1 band each). Values outside a gray scale are blue (0,0,255) above and red (255,0,0) below,
as the boxes at the ends of Origin's colour scale show.

### Contour fill and lines

For every cell of the matrix and every band its polygon is cut along the level lines: the corners that lie in the
band plus the points where each of the four edges reaches the lower or the upper level of the band (linear along
edges), taken in order around the cell. Of a cell with one missing corner the triangle of the other three is drawn
this way and the rest is a hole; a cell with more missing corners is a hole (the outline of Origin's fill around a
block of missing cells). Contour lines still leave such cells out. Each band is one path, painted
from the lowest band up, and each band reaches 5 % of a band into the next one so that no hairline of the
background shows between them. Level lines are traced with marching squares (a saddle is decided by the mean of
the four corners) and joined into polylines; all lines of the plot are one path. A line label sits on the longest
line of its level, at a place that differs from level to level (a fraction `0.2 + 0.6 * frac(j * 0.618)` of the
way along the line), on a white box; labels are left out where the line is shorter than 1.5 times the label.
Origin places its labels by a rule we did not find (they stand at various places on the loops); the exact
places differ.

### Heat map

One block per cell, centred on its coordinates, coloured by its band; blocks of equal colour in a row are merged
and every block extends 0.8 pt to the right and down under its neighbours (they are painted from the top left) so
that no hairline shows. Cells without a value take the colour of missing values.
- A map of more than 200,000 blocks (neighbouring cells of one band in a row are one) is written as one picture with a
  dot per cell, also in SVG, PDF, EPS and EMF; on an axis that is not linear, with 4096 dots over the layer. Argos's choice.

### Colour scale

A bar to the right of the frame, as tall as the frame: it starts `0.0875 * page width` right of the frame and
is `0.04625 * page width` wide. The top and bottom cells, for values above and below the scale, are each as tall
as one band (`1 / (n + 2)` of the bar; measured with 5, 15, 30 and 48 bands); between them the `n` bands. A tick (3 pt) and a label (8 pt) stand at each major level, the first at
the bottom edge of the bands and the last at the top; the whole bar has a 0.75 pt black outline. The title
(12 pt) is centred over the bar, 0.45 of its size above the frame's top; the default is the Z label of the
matrix. (Origin writes the placeholder "Color Scale Title" when there is no label; Argos writes nothing.) Axis
titles default to the X and Y labels of the matrix (long name and units in parentheses).

### From XYZ columns

XYZ columns that fill a regular grid (at least two columns and two rows, a value in every cell) are first made into a
matrix (section 5) and drawn as above, as a contour plot or a heat map. A heat map of other points is refused.

A contour of other points, a grid with a gap among them, is drawn on triangles (`calc/tricontour.rs`,
`core/contour_mesh.rs`, `plot/field/mesh.rs`; T784). This follows the algorithm OriginLab publishes for contours of
worksheet data ([W:origin-help/create-contour-graph], "Algorithm for Creating a Contour from a Worksheet"):

- **Triangles:** the Delaunay triangulation of the points in the plane of X and Y, with X and Y as they are (Origin
  since 2016; [W:quick-help/contour_surface_from_xyz_look_different_in_2016]). The plot ends at the outermost points
  (Data Boundary). The tests of the triangulation are exact, so ranges of X and Y that differ by many powers of ten
  give the true triangles too.
- **Lines:** a level crosses a side of a triangle when one end is above it and the other is not; an end exactly on the
  level counts as below (the published rule lowers it by 1e-15). The crossing is at
  `x_i + (x_j - x_i) / (z_j - z_i) * (z_c - z_i)`, and the same for Y. A line runs from triangle to triangle through
  the sides they share, from border to border or round in a loop. The crossings are joined by straight lines.
- **Fill:** each triangle is cut along the level lines, so the bands meet the lines exactly. A value that is on a level
  but for rounding (0.2 on a level of 0.20000000000000018) leaves no hole.
- **Range of the levels:** from the lowest and the highest data point. (Up to T784 Argos read the surface off a grid of
  50 to 250 places, which cut off peaks between the places and left steps at the border.) A value that is beyond an end
  of the scale by its rounding only is in the scale, in heat maps and contours of matrices too: 0.3 is not below an
  automatic lower end of 0.30000000000000004.
- **Values outside levels set by hand** have the colours of the ends of the colour scale.
- **Show Grid Lines** draws the triangles, **Show Data Points** the points ([W:origin-help/pd-dialog-colormapcontour-tab]).
- **Custom Boundary** ([W:origin-help/pd-dialog-contourinfo-tab]) takes an X and a Y column, whose rows in order are the
  corners of an outline. Fill, lines and triangles are cut along it. The levels, the axes and the data points are not
  changed by it. It does not reach beyond the data: the help describes filling the space between the data and a
  boundary only together with smoothing (for the Layer Boundary), which Argos does not have.
- **Angle and radius** (Polar Contour) are first turned into `x = r cos(angle)`, `y = r sin(angle)`, as published, so
  points all round the circle leave no open wedge. A boundary is then an angle and a radius too. Nothing is drawn below
  the lower limit of the radius axis: the hole in the middle stays empty, as in the other polar plots (Argos's choice).
  A full grid of angles and radii is drawn as Origin does it (measured, 7k).
- **A, B and C** (Ternary Contour) are first placed in an equilateral triangle. A boundary takes three columns.

Argos's own choices, where the published pages say nothing: rows without X, Y or Z are left out; rows at the same place
are averaged (measured in Origin for XYZ Surface Area, analysis-tools.md section 18, and for a regular grid, section 5);
full grids keep the drawing of matrices until their triangles are shown or a boundary is set; the triangles are drawn in
the colour and half the width of the level lines, the points as 3 pt dots in the same colour; rows of a boundary without
two numbers are left out, and a boundary of fewer than three points does nothing. When the ranges of X and Y differ by
more than about 1e13, the points are on one line as far as the numbers can tell; each is then first divided by its
range. A triangle along the border with less than 1e-10 of the whole area is left out: it is there only because points
of a straight border are off it by their rounding. The 2D Integrate gadget reads the triangles at 50 to 250 places on
each side.

Points on one line, or fewer than three, are refused with the reason.

**Boundary line (T784).** Color Map/Contours has a Boundary group with a tick Show (off by default; a plot without it is
saved as before) and the colour, width and dash of the line; the line starts as the contour's line style. It is drawn
over the fill and the level lines, on every contour plot of XYZ columns, of a matrix and of a grid:
- on triangles: the sides of the drawn triangles that border no other drawn triangle, so the outline of the drawn area;
  a custom boundary adds its own outline inside the triangles (its pieces along one side are merged). Where it runs along
  the edge of the data, the line is drawn once. A polar hole's edge is not drawn (Argos's choice).
- on a matrix or a full grid: the sides of the polygons of the cells with at least three values that no other such
  polygon shares. A missing value leaves a triangle round it, so its outline is drawn too. A polar grid closed round
  the circle (angles 0 to 330 in steps of 30, say, or 0 to 360 with both ends in the data) has no line at its seam: its
  last angle counts as the first one. Where only one of the two cells at the seam is drawn, the seam is border.
- the sides are joined into lines before they are written (a closed outline is one closed subpath), so a dash runs on
  along the border instead of restarting at every side. Argos's choice; whether Origin dashes it the same is not measured.
- a heat map has no boundary line. Origin's published pictures show none; whether Origin draws one is not measured.

**Extract Contour Lines (T784).** The right-click menu of a contour plot's layer has Extract Contour Lines. It writes
the level lines that are drawn into a new workbook "Contour lines", one undo step: per drawn level one X and one Y
column (the long name X or Y, the comment "Contour level L"), one row per point. Lines of one level follow each other
and an empty row separates two of them; a closed line repeats its first point at its end. The values are in the units
of the axes (data units, not page or logarithmic ones), and for a polar plot angle and radius, for ternary A and B
(what the data has). It uses the same function as the drawing (`plot/src/field.rs`, `contour_lines`), so the lines of
the triangles are cut by a custom boundary and by a polar hole, as they are drawn. A heat map, or a layer without
levels or data, is refused with the reason. Argos's choice: the workbook holds only these columns, with no source row.
- A line with a point that has no place on the page (0 on a logarithmic axis) is not drawn, and not written either.
- A contour whose lines are off (a Polar Contour starts with them off) is refused: "turn on its lines to extract them".
  The lines are not written for a level that is not drawn.
- A 3D surface (a colour map of a 3D space, or wire frame and 3D bars) is refused: "Only a contour plot has contour
  lines"; its menu has no item.
- Polar angles of scattered points: the first angle of a line is taken into the data's range (from the lowest angle,
  one turn long), and each following point moves by whole turns so that no step is longer than half a turn. A line that
  goes round the circle therefore passes the end of the range (say 400 after 350), and a closed line's closing point is
  its last one. Argos's choice: Origin's columns for such a line are not measured.
- A full polar grid's lines run from 0 to 360 degrees at the same place, as they are drawn; they are open in the list.

**In the app:** Plot Details lists the contour under its layer and opens on it, for XYZ columns, a matrix and a grid:
the tab Color Map/Contours has Color Fill and the Boundary group, and for XYZ columns also Show Grid Lines and Show Data
Points; Contouring Info (Data Boundary and Custom Boundary with its columns) is for XYZ columns only.
**Command line:** `argos matrix plot` with `--show-triangles`, `--show-points` and `--boundary X,Y`.

**Checked** against scipy (the triangles, also of 1000 points with ranges in the ratio 1024 and 3000 points with 16384;
the values between the points, the crossings and the length of the lines) and shapely (the areas inside a boundary),
`tools/tricontour-ref.py`. Not measured in Origin: which diagonal it takes where four points are on one circle, points
at the same place, the look of the triangles and points, whether a line is drawn along the boundary, and the layout of
the workbook that Extract Contour Lines writes.

## 7. Command line (`argos matrix`)

| Command | What it does |
|---|---|
| `matrix new -o P --cols N --rows N --x-range=A:B --y-range=A:B --formula F` | adds a matrix to project P (made if needed) |
| `matrix convert INPUT -o P --xyz --method auto\|regular\|sparse\|renka-cline\|shepard\|tps\|kriging\|weighted-average\|nearest [--cols N --rows N] [--quadratic-factor N --weight-factor N] [--smoothing L] [--radius R] [--min-points N] [--duplicates mean\|median\|max\|min\|sum] [--x-range=A:B --y-range=A:B] [--no-extrapolation]` | XYZ Gridding (section 5b); without `--method` the points must lie on a regular grid |
| `matrix convert INPUT -o P [--xyz] [--columns A,B,C] [--layout none|x-across|y-across] [--labels none|row1|param:L] [--coords-in-first-column] [--tolerance 5] [--linear-fit] [--no-trim]` | worksheet or XYZ columns of a data file or project to a matrix |
| `matrix convert INPUT -o P --expand N [--order rows|columns] [--columns A,B,C]` | Convert to Matrix > Expand (section 7n): every N worksheet rows (columns) make one matrix row (column) |
| `matrix set P [--formula F] [--cols N --rows N --x-range --y-range]` | Set Values and Set Dimensions |
| `matrix transform P transpose|flip-horizontal|flip-vertical|rotate-cw|rotate-ccw|rotate-180|expand|shrink [--cols f --rows f] [--coordinates]` | structure operations |
| `matrix filter P average|horizontal-prewitt|vertical-prewitt|horizontal-sobel|vertical-sobel [--padding zero|map|repeat] [--in-place]` | Special Filter (section 7m), into a new matrix window or over the values |
| `matrix custom-filter P (--kernel "1 2 1; 2 4 2; 1 2 1" \| --kernel-matrix MBook2) [--no-divide] [--padding zero\|map\|repeat] [--matrix MBookN] [--in-place]` | Custom Filter (section 7q): a kernel typed in or the active sheet of another matrix, into a new matrix window or over the values |
| `matrix integrate P [--matrix --sheet]` | 2D Volume Integrate (section 7o): `volume` and `cells left out` |
| `matrix replace P --condition eq\|lt\|le\|gt\|ge\|ne --find N\|-- --replace N\|-- [--tolerance 0.01] [--absolute] [--keep-sign] [--else-missing] [-o FILE]` | Replace (section 7o) in place, one undo step; reports the cells found |
| `matrix interpolate P [--method nearest\|bilinear\|spline] [--cols N] [--rows N] [--x-range A:B] [--y-range A:B] [-o FILE]` | 2D Interpolate/Extrapolate (section 7o), into a new matrix book |
| `matrix export P -o FILE [--separator tab\|comma\|space\|comma-tab\|comma-space\|semicolon] [--xy]` | Export ASCII (section 7o); a `.csv` file takes comma (default) or semicolon |
| `matrix to-sheet P [--method direct|xyz] [--layout ...] [--y-const-first] [--skip-missing] [--export FILE]` | matrix to a new worksheet |
| `matrix stats P` | n, missing, mean, sd, min, max, sum |
| `matrix plot INPUT -o fig.png [-t contour|contour-lines|heatmap] [--xyz X,Y,Z] [--major N --minor N --z-min --z-max] [--lines|--no-lines] [--labels] [--show-triangles] [--show-points] [--boundary X,Y] [--no-scale] [--palette ...] [--save P]` | heat map or contour plot of a matrix or of XYZ columns |

`--matrix` and `--sheet` choose a matrix window and sheet. Results are saved back to the project (or to `-o`);
saving as `.opj` stores the matrix books in the Origin project too (T472: sheets, size, numbers, X/Y range; the
Z labels, T473; the X and Y labels are left out with a warning); a companion `.opj.argos` is written beside it only
when something is left out, such as those labels.

## 7a. The matrix window in the app (T192 slice 2, 2026-11-19, not measured)

- File > New > Matrix... and the Standard toolbar's New Matrix add a matrix book with one sheet of
  Origin's default size (32 x 32 missing values), named MBook1, MBook2, ..., as one undo step
  ("New matrix"). Argos asks for no size first; Set Dimensions is the later Matrix menu.
- The window shows the active sheet's cells in a grid, with the column numbers across the top and the
  row numbers down the left. Missing values show as `--`, and numbers use the General format. A book
  with more than one sheet shows its sheet tabs below the grid. A tab click changes the active sheet as
  view state, with no undo step.
- A double click on a cell edits its number. Enter or a click elsewhere writes it as one undo step
  ("Edit matrix cell"). Esc cancels. Empty text or `--` clears the cell. Text that is not a number
  changes nothing and says so on the status bar.
- Only the columns and rows in view are laid out (T824, Argos's choice), so a frame costs the same
  for 100 and for 10,000 columns. The scroll bars span the whole sheet, and the column and row numbers
  stay at the edges. A column starts 72 points wide; dragging the line at its right sizes it (30 at
  least), and a double click on that line fits it to its number and the cells in view. Sized widths are
  kept per sheet while the window is open and are not saved. A cell being edited keeps the text and the
  keyboard when it is scrolled out of view; typing brings the cell into view, clear of the numbers, and of a
  cell wider than the window its right end, where the text is (T825). The last row and column scroll clear
  of the scroll bars, which lie over the content (T825). A
  matrix being edited is closed with its project, and another project's window starts at its first cell.
- In a sheet of millions of rows or columns the scroll position is an `f32` and is rounded (at 4,000,000
  rows to 8 points), so a small turn of the wheel may move by more or not at all; the rows and columns
  shown are evenly spaced and the last ones are reached.
- Not yet in the app: the Matrix menu (Set Values, Set Dimensions, Transpose, ...), X/Y coordinate
  headers, Plot > Contour/Heat Map from a matrix window, and Convert to Matrix in
  the Worksheet menu. The command line already has all of these (section 7).

## 7b. The Matrix menu and Plot > Contour/Heat Map in the app (T192 slice 3, 2026-11-19, not measured)

- A matrix window has its own menu bar: File, Edit, View, Plot, Matrix, Image, Analysis, Tools, Window, Help. Each item of
  the Matrix menu works on the active sheet; an operation that changes it is one undo step named after it (section 4).
  - **Statistics:** written to the Results Log, no undo step (section 4).
  - **Set Matrix Values...:** a formula in i, j, x and y.
  - **Set Dimensions/Labels...:** columns, rows and the X and Y ranges, filled from the sheet.
  - **Transpose.**
  - **Rotate90:** 90 CCW, 90 CW, 180.
  - **Flip:** Horizontal, Vertical. The coordinates are not mirrored.
  - **Expand...** and **Shrink...:** column and row factors, 2 by default.
  - **Convert to Worksheet:** Direct, with no coordinates, into a new workbook.

  The labels follow Origin's documented Matrix menu but are not measured. A window shows the refusal
  of its operation (for example a bad formula) and stays open.
- Plot > Contour/Heat Map > Color Fill, B/W Lines + Labels and Heat Map make a graph from the
  sheet's templates (section 6). In a matrix window they plot the active sheet. In a workbook they plot
  three selected columns, in selection order, as X, Y and Z: a contour from scattered or gridded
  points, and a heat map only from points on a regular grid. Gray Scale Map, the polar and ternary
  contours and the profiles stay grey.

## 7c. Worksheet > Convert to Matrix in the app (T192 slice 4, 2026-11-19, not measured)

- **Direct** converts the selected columns, or every column of the active sheet when none is
  selected, to a new matrix book. It uses `w2m` with Origin's defaults (section 5): no coordinates,
  5 % tolerance, empty rows and columns trimmed. Argos opens no options window; the command line
  has the options (`argos matrix convert`).
- **XYZ Gridding...** opens a window: the X, Y and Z columns (three selected columns, or the sheet's XYZ columns,
  with one selected column as Z), the method (section 5b, default Automatic), Columns and Rows, the method's
  parameters, Replace Duplicates With, the X and Y ranges and No Extrapolation outside Boundary. Only the settings the
  method uses are shown. A refusal is shown in the window. OK makes the matrix as one undo step. Argos has no
  preview panel, no virtual-matrix output, one Z column at a time and no XYZ Log Gridding.
- **Expand...** joins every few worksheet rows or columns into one matrix row or column (section 7n). It opens a
  small window. Until 2026-12-23 Argos had a grey entry "Extract" here. That was a misreading: the owner looked
  at Origin's menu on 2026-12-23, and the entry is called "Expand".
- Each conversion is one undo step ("Convert to Matrix").

## 7d. Analysis > Mathematics > Inverse (T193, 2026-11-20; measured by T290, 2026-11-21)

Measured against Origin 2016's `minverse` (inputs `im`, `om` = new; probes in `re-workspace/scratch/t290`).

- **Where:** the matrix window's Analysis > Mathematics > Inverse..., and the same item in the workbook
  and graph Analysis menus. The item is disabled unless a matrix window is active. One undo step
  ("Matrix Inverse"). Argos opens no options window: `minverse` has only its input and output.
- **Output (measured):** a new matrix book with the next free MBookN name and no long name. It holds one
  sheet named "Inversed1" on the default ranges: X from 1 to the number of columns, Y from 1 to the number
  of rows. The input's ranges are not kept.
- **Full rank, square:** the inverse (Argos: Gauss-Jordan with partial pivoting; Origin's values agree to
  1e-14). Badly scaled matrices of full rank are inverted as they are: `diag(1e-17, 1)` gives `diag(1e17, 1)`.
- **Otherwise (singular, or not square, measured):** Origin computes the Moore-Penrose pseudoinverse,
  `cols x rows`, and warns that the matrix is not full rank in a message box. Every non-square matrix gets
  the warning, even one of full column rank. Singular values at or below `max(rows, cols) * eps * s_max`
  count as zero. Argos warns on the status bar.
- **Full-rank test:** not documented. Argos's rule reproduces all 25 measured cases. Rows, then columns,
  are scaled to a largest entry of 1, and a row or column whose largest entry squares to 0 (below about
  1.5e-162) fails. Then LU with partial pivoting fails at a pivot no larger than `n * eps`.
  `[[1, 2], [2, 4 + 1e-15]]`, `[[1, 2, 3], [4, 5, 6], [7, 8, 9]]` and `diag(1e-200, 1)` fail;
  `[[1, 1], [1, 1 + 1e-10]]` and `diag(1e-160, 1)` pass.
- **Missing cells (measured):** they are not refused. A missing cell takes part as Origin's internal
  missing number, -1.23456789e-300, so in effect as 0: `[[1, --], [3, 4]]` gives `[[1, ~0], [-0.75, 0.25]]`.
  Origin's ~0 cell is 3.086e-301 (the number's trace); Argos's elimination order gives 0.
- **Argos internals:** `argos_calc::minverse::minverse`, `MatrixSheet::inverse`, `Project::matrix_inverse`.

## 7e. Analysis > Signal Processing > FFT > 2D FFT and 2D IFFT (T196, 2026-11-20; measured in T287)

- **Where:** the matrix window's Analysis > Signal Processing > FFT and the workbook and graph
  Analysis menus. The items work on the active matrix window and are disabled otherwise. Each run
  makes a new matrix book ("2D FFT of MBookN" / "2D IFFT of MBookN") as one undo step.
- **2D FFT:** transforms the active sheet's values into five sheets: Real, Imaginary, Amplitude
  (|F|), Phase (atan2, in radians) and Power (|F|^2).
- **2D IFFT:** uses the book's sheets named Real and Imaginary when it has both, of one size, so a
  2D FFT book transforms back. Otherwise it uses the active sheet as real values. It writes Real and
  Imaginary.
- **Conventions:** numpy's `fft2`/`ifft2`. The forward transform is not normalized, and the inverse
  divides by rows x cols, so IFFT(FFT(a)) = a. The output is not shifted: the zero frequency is the
  first cell. Missing values are refused.
- **Measured in Origin 2016 (T287, 2026-11-21).** `fft2` with its defaults on a 4 x 4 matrix wrote a
  book `FFT2result1` with sheets `FFT2_Complex1` (complex cells), `FFT2_Amplitude1`, `FFT2_Phase1`
  (radians) and `FFT2_Power1` (|F|^2); every value equals numpy's `fft2` (not normalized, not
  shifted: the sum 125 in the first cell, the same phase signs). `ifft2` on the complex sheet gave
  the input back exactly (divided by rows x cols) in `IFFT2Result1` / `IFFT2_Complex1`. Argos's
  numbers therefore match; it splits the complex sheet into Real and Imaginary (its cells are real
  numbers) and now writes Power too. Origin's other `fft2` options (shift, normalization, windows)
  were not probed.

## 7f. File > Import > Binary 2D Array (T199, 2026-11-20; measured by T294, 2026-11-21)

Measured against Origin 2016's `impBin2D` (its window and LabTalk runs; probes in `re-workspace/scratch/t294`).

- File > Import > Binary 2D Array... asks for a file. Origin's file window offers *.img, *.b2d and all
  files; Argos's lists all files. Then the options window opens with Origin's fields and defaults:
  - **Number of Columns:** 128.
  - **Byte Length:** 1, 2, 4, 8 or 16; 2 by default.
  - **Signed/Unsigned:** Unsigned (default), Signed or Floating Point.
  - **Big-Endian:** off.
  - **Header Bytes:** 0.
  - **Transpose after import:** off.
  - **Output:** the active matrix sheet.
  Argos also shows the number of rows the options give.
- **Rows (measured):** the file's numbers after the header, rounded up to whole rows; there is no Rows
  option. When the file ends inside a row, Origin adds that row as all zeros, leaves out the numbers that
  are there, and reports the import as failed. Argos does the same and warns on the status bar. Bytes past
  the last whole row do not add one.
- **Types (measured):** integers are 1, 2 or 4 bytes long, signed or unsigned. Floating point numbers are
  4 or 8 bytes long, or 16, of which Origin reads the first 8 bytes as a double. Origin refuses 8- and
  16-byte integers, 1- and 2-byte floats, 0 columns and a header that is not inside the file, and leaves
  the matrix as it was. A NaN float is a missing value; infinite floats stay infinite.
- **Transpose:** the rows become columns after the import.
- **Output (measured):** into the active matrix sheet, whose X and Y ranges, sheet name and book long name
  stay. Argos does the same when a matrix window is active. With a workbook active Origin writes the
  numbers into its worksheet; Argos instead makes a new matrix book whose long name is the file's name.
  The import is one undo step ("Import Binary 2D Array").
- Not built: Origin's import filters and templates for binary files, Results Log Output, and several
  frames from one file.

## 7g. Plot > Contour/Heat Map > Gray Scale Map (T201, 2026-11-20; measured by T297, 2026-11-21)

Measured on Origin 2016's picture of its CONTGRAY template (`worksheet -p 226 contgray` on a 41 x 41 matrix,
`re-workspace/scratch/matrix/o_contgray.png`).

- **Drawing:** a block per matrix cell, as the heat map draws it, in the contour templates' frame. The axes
  reach half a cell beyond the first and last column and row. X tick labels are upright, unlike the heat
  map's. No level lines.
- **Levels:** the usual range rule (section 6), split into 8 major steps of 6 bands (48 bands). The test
  matrix gave -5 to 9.95 with labels -5.000, -3.131, ..., 8.081, 9.950.
- **Colours:** Origin's 32 grays from black (lowest) to white (highest), each covering 2 or 1 of the 48 bands
  (section 6, Colours). The colour scale has a blue box above it and a red one below it, the colours of
  values outside the scale.
- Template `grayscale` (`FieldTemplate::GrayScale`), also `argos matrix plot --template grayscale`.
- **Not measured:** Origin's colour scale title ("Color Scale Title" in the picture; Argos draws none, as
  for the other templates) and the gray for 32 bands or fewer.

## 7h. File > Import > Image (T204, 2026-11-20; measured by T301, 2026-11-21)

Measured against Origin 2016's `impImage` on PNG, BMP, GIF and JPEG pictures of 3 x 2 pixels (probes in
`re-workspace/scratch/t301`).

- File > Import > Image... reads a PNG, JPEG, GIF or BMP picture into a **new** matrix book, as one undo
  step ("Import Image"). Origin makes a new book whatever window is active, a matrix too (measured); so
  does Argos.
- **Names (measured):** the book's short name is the file's stem, cleaned by the window-name rule and
  numbered when taken (`gray`, then `gray1`, `gray2`). Its long name is the file's name with the extension
  (`gray.png`). The sheet of a gray picture is named after the stem too.
- **Ranges (measured):** X from 0 to cols - 1 and Y from 0 to rows - 1, not the default 1 to 10. The first
  matrix row is the picture's top row.
- **Values:** a gray picture gives its levels, 0 (black) to 255 (white), as Origin's image converted to
  data (`img2m type:=byte`) does (measured). Origin keeps a colour picture as one RGB image; converted to
  data its values are round((2R + 5G + B) / 8), the Color to Gray weights (measured: red 64, green 159,
  blue 32). Argos keeps the channels instead (T218): three sheets, Red, Green and Blue, each 0 to 255, so
  every matrix tool works on each of them; Image > Conversion > Color to Gray gives Origin's gray values.
- TIFF and other formats are left.

## 7i. The Image menu on a matrix (T207, 2026-11-20; partly measured against Origin 2016 in T278)

- **Where:** the matrix window's Image menu and the workbook's Image menu. The items work on the
  active matrix sheet, in place, as one undo step each ("Image Brightness", ...). They are disabled
  unless a matrix window is active. Missing cells stay missing.
- **Adjustments:**
  - Brightness adds a percentage of the sheet's range (-100 to 100, 10 by default) and keeps the
    results inside the range (T278).
  - Contrast stretches the values about their mean by a factor (1.5 by default).
  - Gamma maps each value's place t between the sheet's lowest and highest value to t^(1/gamma)
    (1.5 by default).
- **Arithmetic Transform > Math:** +, -, * or / by an operand. Division by zero is refused.
- **Conversion > To Binary:** 1 where the value is between Low and High (both included), else 0
  (T278). Low starts at the sheet's mean, High at its largest value.
- **Geometric Transform:** Rotate by 90 CCW, 90 CW or 180 (90 swaps the size), and Flip, horizontal
  or vertical.
- **Spatial Filters:** these run with no window, on 3 x 3 neighbourhoods. Edge cells repeat
  outward.
  - Smooth: the mean.
  - Sharpen: 5v minus the four neighbours.
  - Edge Detection (T285, measured): opens a window with Edge Filter (Sobel or Prewitt, Horizontal,
    Vertical or both; Sobel Horizontal/Vertical by default) and Threshold (0 by default). A cell is 1
    where the filter's response, in levels of 0..255 over the sheet's range, is above the threshold,
    else 0 (Origin writes 255 and 0). The response is the weighted difference across the cell divided
    by the kernel's weight (4 for Sobel, 3 for Prewitt), so a step of k levels gives k: Origin 2016's
    `imgEdge` marked steps of 10, 20, 40 and 80 levels while `t:=` was below the step (5, 10, 30, 60)
    and not at it, with Sobel and Prewitt alike. Horizontal finds horizontal edges (change from row to
    row), Vertical vertical ones; both take the larger. Origin's default filter, Laplace horizontal, and
    its other Laplace and compass gradient filters are not built (the Laplace scale could not be pinned
    down: between 1/4 and 1/8 of the step).
  - **Median (T284, measured):** opens a window with the window size (2 by default, as Origin 2016's
    `imgMedian`). The median of a d x d window with the edge cells repeated outward; an even window
    reaches one cell further forward (right, down) than back, and the lower of the two middle values is
    taken. Matches every cell of `imgMedian d:=2`, `d:=3` and `d:=5` on a 5 x 5 image (through
    `m2img`/`img2m`). Missing cells stay missing and are left out of their neighbours' windows.
- **T210 additions:**
  - **Levels:** input low/high, which start at the sheet's range, to output low/high (0..255). Values
    outside the input range take the nearest end.
  - **Subtract:** the active sheet of another matrix book of the same size, cell by cell.
  - **Crop:** 1-based first and last row and column, with the cells' X and Y coordinates kept.
  - **Resize:** a new size with the ranges kept. Interpolation Nearest (the default, as Origin
    2016's `imgResize interpolate:=normal`, T282: new cell k takes old cell floor(k old / new), so
    3 to 5 repeats 0 0 1 1 2 and 3 to 6 doubles every cell) or Bilinear (end to end; a missing
    neighbour makes a missing cell). Origin's `resample` and `bicubic` are LEADTOOLS filters whose
    numbers fit no plain bilinear or bicubic formula (3 to 5 resample gave levels 0 32 48 64 64 for
    0 32 64), so Argos does not copy them.
  - **Crop** (T282): Origin's `imgCrop x:=1 y:=0 w:=2 h:=2` kept columns 2 and 3 of rows 1 and 2
    (x and y count from 0 at the top left); Argos's 1-based first and last row and column select the
    same cells.
- **Conversion (T218):** these need a book with Red, Green and Blue sheets of one size; any other
  book is refused with a note.
  - **Color to Gray:** a new book "Gray of MBookN" with `(2 R + 5 G + B) / 8`, the weights of Origin
    2016's `imgC2gray` (T280, measured on a 2 x 2 PNG: red 64, green 159, blue 32, (200, 100, 50)
    119 of 255; Origin rounds to whole levels, Argos keeps the fraction). The image importer's own
    gray picture (File > Import > Image as gray) still uses Rec. 709 weights (not measured).
  - **RGB Split:** three new one-channel books, "Red of MBookN" and so on.
  - Each is one undo step.

- **Measured in Origin 2016 (T278, 2026-11-21;** `re-workspace/scratch/image-measure/`**).** Origin's
  image tools (`imgBrightness`, `imgContrast`, `imgGamma`, `imgBinary`, `imgSharpen`, `imgFlip`,
  `imgRotate`, ...) refuse a numeric matrix: it is first converted with `m2img`, which scales the
  data's range to 8-bit levels 0..255 in a new book, and `img2m` brings the result back as 16-bit
  numbers (level x 257) in another new book. On a 5 x 5 ramp 0..240:
  - `imgBrightness a:=10` added 26 levels (10 % of 255) and saturated at 255; `a:=-20` took 50
    away, stopping at 0. Argos now adds the percentage of the range and clamps (one level apart from
    Origin's rounding).
  - `imgGamma a:=2` gave `255 (L/255)^(1/2)` (11 to 53, 21 to 73): the formula Argos already uses on
    the range. Origin's default gamma is 1 (Argos's window starts at 1.5).
  - `imgBinary t1:=60 t2:=180`: levels from 60 to 180 white, the rest black. Argos's To Binary is now
    that band.
  - `imgFlip` (default) mirrors left to right, `imgRotate angle:=90` turns clockwise (the first row
    becomes the first column read bottom up): Argos's Flip Horizontal and Rotate 90 CW already match.
  - `imgContrast a:=50` scaled the levels by about 1.42 about a level near 53, not the mean, and
    `imgSharpen s:=100` moved a ramp by a few levels; neither follows a formula Argos could confirm
    (both are LEADTOOLS routines), so Argos's Contrast factor and 3 x 3 Sharpen stay its own.
  - Argos keeps the numbers in place (no 8-bit conversion, no new books).

## 7j. Analysis > Fitting > Nonlinear Surface Fit on a matrix (T221, 2026-11-20, not measured)

- The matrix window's Analysis > Fitting > Nonlinear Surface Fit... first writes the active sheet to
  a new workbook of X, Y and Z columns (`m2w` XYZ, X constant first, missing cells skipped), as one
  undo step ("Matrix to XYZ for surface fit"). It then opens the usual surface-fit window (Find Z,
  the 22 surface functions) on that workbook's Z column.
- **Argos choice:** Origin fits a matrix directly; Argos goes through XYZ columns, so the fit
  results, residuals and report are those of an ordinary XYZ surface fit.

## 7k. Plot > Contour/Heat Map > Polar Contour (T225, 2026-11-20; measured by T399, 2026-11-23)

**Origin 2016 (measured through its menu on a 12 x 5 grid of angles 0..330 and radii 1..5 with z = r cos(angle);
`re-workspace/scratch/t399`):** it needs the three columns designated X, Y and Z (else "To make this plot, you need
to select columns designated as 'XYZ'"). It draws a colour-fill contour with **no level lines** in a polar layer:
0 degrees at the top, the angles clockwise, labelled every 30. The radius axis runs from the smallest radius (1, at
the centre) to the largest (5), step 0.5. The levels are 8 major steps of 5 bands (-5 to 5). The rainbow is
**reversed** (blue at the highest value, red at the lowest), with a light gray box above and a black box below on
the colour scale, titled with the Z column's name. The fill **closes round the circle**: the wedge from 330 back
to 0 is filled.

- Polar Contour theta(X) r(Y) and r(X) theta(Y) take three selected worksheet columns. The first
  item reads them as angle (degrees), radius and Z; the second as radius, angle and Z.
- They make a colour-fill contour (the Contour - Color Fill template's levels, palette and colour
  scale, section 6) in Origin's polar page and layer (graphing 14.18). A full grid of angles and radii is
  drawn cell by cell, and every vertex goes through the polar layer's mapping, so the bands follow the
  circle; other points are drawn on triangles (section 6). It is one undo step ("New graph").
- **Argos choices:**
  - Edges between vertices are straight on the page, so a coarse grid shows facets.
  - The middle below the lower limit of the radius axis stays empty, on triangles too.
  - As Origin's: north up and clockwise, no level lines, the reversed rainbow (`FieldPalette::RainbowReversed`,
    gray above and black below), the radius axis from the smallest radius, and a grid whose angles stop one even
    step short of 360 closed round the circle (`FieldGrid::wrap_full_circle`).
  - The polar grid (rings and spokes, the template's grey, 0.5 pt) is drawn over the colours of a new Polar Contour, so
    radius and angle can be read inside the circle (source: T399's brief; the line style is Argos's choice). Its Grid on
    Top of Data box is on for a new one and off in a saved graph that has it off; it is saved with the graph.
- **Ternary Contour, Origin 2016 (measured by T401, 2026-11-23, `re-workspace/scratch/t401`):** with columns X, Y,
  Z, Z (A, B, C in percent and the value) it draws the Contour - Color Fill look: the rainbow (blue lowest), thin
  black lines at the inner major levels, 8 x 5 levels (0 to 100 for values 0 to 100), the colour scale titled with
  the value column's name, a **light gray** box above it and a black one below (the plain colour-fill contour has
  white above). Each side is labelled 0 to 100 every 25 in the data's units and titled A, B, C. Argos copies the
  gray box (`FieldPlot::above_color`) and the sides: 0 to 100 every 25 for percent data (a row whose A, B, C sum to
  99 to 101, or the layer's Percent scale), titled with the columns A (bottom), B (right) and C (left) as the
  ternary scatter does. Fraction data (rows summing to 1) read 0 to 1 every 0.25, and so does the layer's Fraction
  scale; Argos's choice for fractions, not measured in Origin.
- **Ternary Contour (T226):** takes four selected columns, the compositions A, B and C (any common
  total; each point is normalized to fractions) and a value Z. It makes the same colour-fill contour
  in Origin's ternary layer (graphing 14.20), whose frame is narrowed to the field templates' frame
  so that the colour scale fits. The points are joined by triangles where they stand in the layer
  (`FieldSource::Ternary`, section 6), so the sides are smooth. Origin's layout and levels are not measured.

## 7l. Plot > Profile (T234, 2026-11-20, not measured)

- **Image Profiles:** with a matrix window active, in the workbook and matrix Plot menus.
- **Contour Profiles:** with a matrix window, or a graph whose contour or heat map shows a matrix
  sheet, active. Graphs of XYZ columns are refused.
- Both open a window: a horizontal cut at a row or a vertical cut at a column (1-based). OK writes a
  new workbook, "Profile of MBookN at row k", with the cut's coordinates (the X of each column or
  the Y of each row, named after the matrix's X or Y label) and its Z values. It also makes a line
  graph of them. All of this is one undo step ("Profile"). A row or column past the edge is refused.
- **Argos choice:** Origin's profiles are interactive (lines dragged on the graph, with live
  profile panels); Argos makes a static cut.

## 7m. Analysis > Mathematics > Special Filter (T755, 2026-12-22, not measured)

Origin's `specialflt2`, from the search extracts of OriginLab's pages on Special Filter, Custom Filter (`filter2`) and
the Origin C matrix methods `ApplyFilter` and `Padding`.

**Documented**

- It works on a matrix. The window has an input matrix, the filter, the padding option and an output matrix.
- The filters, 3 x 3, first row first:

| Filter | Row 1 | Row 2 | Row 3 |
|---|---|---|---|
| Average | 1 1 1 | 1 1 1 | 1 1 1 |
| Horizontal Prewitt | 1 1 1 | 0 0 0 | -1 -1 -1 |
| Vertical Prewitt | 1 0 -1 | 1 0 -1 | 1 0 -1 |
| Horizontal Sobel | 1 2 1 | 0 0 0 | -1 -2 -1 |
| Vertical Sobel | 1 0 -1 | 2 0 -2 | 1 0 -1 |

- Padding, for the cells outside the matrix: Zero, Map (reflection) or Repeat (the border cells).

**Inferred** from the pages on Custom Filter, `ApplyFilter` and `Padding`; the text found on Special Filter itself
does not say it:

- The filter is centred on each cell, its elements are multiplied by the cells under them (it is not turned
  round first), and the sum replaces the cell. The sign of the Prewitt and Sobel results depends on this.
- Map repeats the immediate neighbours and reflects cells further in only for more than one line of padding. A
  3 x 3 filter needs one line, so Map and Repeat give the same numbers here.

**Argos's choices**

- **Divisor:** the average is divided by the filter's weight, 9, at the border too. `filter2` and `ApplyFilter`
  divide by the weight by default; the text found on `specialflt2` does not say. The Prewitt and Sobel filters
  have weight 0 and are not divided. (Origin 2016's `imgEdge`, section 7i, does scale them, by 3 and 4.)
- **Defaults:** Average and Zero Padding. Zero is the documented default of `filter2` and `medianflt2`; that of
  `specialflt2` was not found.
- **Missing cells:** a missing cell anywhere under the filter gives a missing cell, under an element of 0 too. A
  result that is
  not a finite number is stored as missing, as in Set Values.
- **Output:** a new matrix book "Special Filter of MBookN" whose sheet is named after the filter, or the input
  matrix itself. The size, ranges and labels are the input's. One undo step ("Special Filter").
- The input is the sheet that was active when the window opened; the window names it. The item is in the matrix
  window's Analysis > Mathematics, and in the workbook
  and graph menus, where it is disabled because no matrix window is active.

## 7n. Worksheet > Convert to Matrix > Expand (T818, measured 2026-12-24)

Origin's `wexpand2m`: a matrix that was stored in a text file with fewer columns than it has is put together again.
`argos_core::matrix_expand`; the window is `dialogs/expand_to_matrix.rs`. Measured in Origin with 25 cases (suite
`matrix_wexpand2m`, read back with `m2w`) and a few runs outside the suite for text, filters and names.

- `expand` ("Expand for Every Row/Col", default 1): how many worksheet rows (columns) make one matrix row (column).
- `order` ("Orientation"): Row (default) or Column.
- Inside a group the pieces are joined end to end:

| Orientation | Size, for `n` rows and `w` columns and the number `f` | Worksheet cell (row `r`, column `c`, from 0) goes to matrix cell |
|---|---|---|
| Row | ceil(n / f) rows x (w * f) columns | row r / f, column (r mod f) * w + c |
| Column | (n * f) rows x ceil(w / f) columns | row (c mod f) * n + r, column c / f |

- **Nothing is left out.** An incomplete last group, short columns and empty rows and columns are missing cells, and
  the matrix has the full size of the table above. Direct leaves empty rows and columns out; Expand has no such
  option. A sheet without any number gives an all-missing matrix.
- **X and Y run from 1 to 10**, whatever the size. (Direct counts them from 1.)
- The new sheet is called `ExpandMat1`, and nothing is written as a label.
- **Text cells** in a numeric column are missing. For a column of the format Text, Origin puts the row numbers 1, 2,
  3, ... into the matrix instead of the text (seen in 3 sheets, also where the text looks like a number). Argos
  does not copy that: such cells are missing and the user is told.
- **Rows that a filter hides are skipped**, and the groups are made of the rows that are left. Hidden columns are used.
- A number below 1 is refused.

**Argos's choices**

- **Input:** the selected columns, or the whole active sheet when none is selected. Origin always takes the whole
  sheet, also with columns selected. The window lists the columns; they are joined in the order of the sheet. On the
  command line `--columns` gives the order.
- **An empty sheet** (no rows) is refused; Origin makes a matrix of one empty row.
- **The user is told** (status bar and log; `note:` lines on the command line) of an incomplete last group and of
  text that became missing.
- **Refused** as well: a number that is not whole, and a result over 200 000 000 cells, counted before any memory is
  taken. The window shows the size, or the reason, while the number is typed.
- **Many columns:** above 2,000 matrix columns the window warns that the new matrix window will be slow to draw. The
  matrix window lays out every column in each frame; the conversion itself is quick.
- **Masked cells** are converted like the rest (not measured).
- **While the window is open** it stays with the sheet it was opened for, also when the sheets change places, and
  closes when that sheet is gone. A selected column that was removed meanwhile is left out.
- The long name of the new book is the workbook's, as for Direct. Origin leaves it empty.

**Direct and filters** (measured 2026-12-24 in ten sheets): Origin's `w2m` also skips the rows that a filter hides, and so
does Argos (tests in `crates/core/tests/it/matrix_expand.rs`).

- Coordinates that are counted run from 1 to the number of the last row shown: rows 2 and 4 of 5 give Y from 1 to 4.
- Coordinates read from the first column are those of the rows shown, and must be evenly spaced among themselves.
- With the coordinates across the columns in the first row, the first row *shown* is read. When a filter hides row 1,
  that row stays among the data as well.
- A filter that hides every row is refused.
- Not measured: the conversion of XYZ columns with a filter (Argos uses all rows).

## 7o. Matrix tools: 2D Volume Integrate, Replace, 2D Interpolate/Extrapolate, export as ASCII (T835, 2026-12-26, not measured)

The facts come from OriginLab's published help: Analysis > Mathematics > 2D Volume Integrate (`integ2`), Edit >
Replace (`mreplace`), Analysis > Mathematics > 2D Interpolate/Extrapolate (`minterp2`) and File > Export > ASCII
(`expmatasc`). Nothing here was run in Origin: "not measured" in every part. The edge rules are Argos's choices.
The code is `crates/core/src/matrix_tools.rs`; the file writer is `argos_ops::tabular::write_matrix_ascii`.

**2D Volume Integrate** (menu Analysis > Mathematics, in the matrix window)

- Documented: the volume between the plane Z = 0 and the matrix surface. For each cell between four neighbouring
  points, the mean of the four values times `dx * dy`; the cells are summed. Z below 0 counts negative.
- Documented option: "Interpolate for Missing Value" (default off) and one output, the integral, in the Results Log.
- Argos's choices: `dx` and `dy` are the X and Y ranges divided by the number of gaps, taken as positive, so a
  reversed range gives the same volume. A cell with a missing corner is left out, and the count is reported (no
  "Interpolate for Missing Value" option; the help does not say how it works). Fewer than two rows or two columns,
  or no complete cell, is an error.
- Output: the status bar and the log read `Volume under MBook1: <value>` with 10 significant digits, and a note of
  the cells left out when there are some. The matrix is not changed.

**Replace** (menu Matrix > Replace..., in the matrix window; Origin has it under Edit)

- Documented: the condition (`cond`, default equal): `=`, `<`, `<=`, `>`, `>=`, `<>`. "Find What (-- for Missing
  Value)", "Replace With", "Absolute Error" (default 0.01; values closer than this are equal; not used for `>`,
  `<` and `<>`), "Use Absolute Value in Condition", "Keep Sign if Condition True" and "Set as Missing if Condition
  False" (all off by default). Output Matrix: the input itself.
- Argos's choices: only the active sheet (no "Look In" scope). Equal means `|v - find| < tolerance`; a tolerance of 0
  means `v == find`. `<=` means `v < find` or equal, and `>=` means `v > find` or equal, with the same tolerance.
  `<>` means `v != find` exactly. With "absolute value", `|v|` is compared with `find` as typed. Keep sign: the new
  value is `-replace` where the old value is negative, else `replace`. A missing cell matches only `=` with `find`
  `--`. `<>` with `find` `--` matches every number. A missing cell that does not match stays missing. `Replace With`
  may be `--`. The change is one undo step ("Replace Values"); the status bar says how many cells were found.

**2D Interpolate/Extrapolate** (menu Analysis > Mathematics, in the matrix window)

- Documented: the methods Nearest, Bilinear, Bicubic Convolution, Spline (the default; the help points to NAG
  `e02dec`, a bicubic B-spline), Biquadratic and Bicubic Lagrange; Number of Cols and Rows, first and last X and Y
  (automatic by default); "Missing Value Pretreatment" (Skip or Renka-Cline).
- Implemented: Nearest, Bilinear and Spline. Spline is the tensor product of cubic splines with not-a-knot ends (3
  points along a direction give a parabola, 2 a line, 1 a constant), computed with `argos_calc::interp1` first along
  each row and then along each new column. Left out: Bicubic Convolution, Biquadratic, Bicubic Lagrange and
  Renka-Cline (the help does not give their windows or edge rules).
- Argos's choices: the default size and ranges are the input's. Outside the input range Bilinear and Spline continue
  the end piece, and Nearest takes the edge. A tie in Nearest takes the higher index (y = 1.5 between rows at 1 and 2
  takes the row at 2). Missing values: Spline refuses the input ("fill the missing ones first"); Nearest and Bilinear
  give a missing result wherever one of the cells they use is missing (Bilinear: any of the four neighbours, also
  with weight 0).
- Output: a new matrix book, long name `Interpolation of MBook1` (the book's name), with the sheet's name and its
  X, Y and Z labels copied. One undo step ("2D Interpolate/Extrapolate").
- Checked: the numbers of a 4 x 5 input onto 4 x 3 for each method, against scipy (`RectBivariateSpline` with
  `s = 0`, `RegularGridInterpolator`) in the tests; the same size and ranges give the input back.

**Export as ASCII** (menu File > Export > Matrix as ASCII..., in the matrix window)

- Documented: file types `.dat` (the default), `.txt` and `.csv`; separators Tab (default), comma, space, comma and
  tab, comma and space; for `.csv` a comma (default) or a semicolon; "Full precision" (on); missing values as `--`
  (on); "Export XY Coordinates" (off).
- Argos's choices: one line per matrix row, the first row first, lines ending in CR LF as the other ASCII exports.
  With XY coordinates, the first line is a missing value (`--`) and then the X values; every other line is the Y value
  and then the values of that row. There are no label rows. A semicolon `.csv` writes decimal commas, as the
  worksheet writer does. The file is written from a worksheet made for the export only; the project is not changed.

**Command line** (section 7): `matrix integrate`, `matrix replace`, `matrix interpolate` and `matrix export`, with the
options of the menus. `matrix interpolate` saves a new matrix book, as `matrix filter` does. There is no matrix tool
in the MCP server.

**Not measured**: every number and edge rule above, in particular the missing-value rules (Origin is known to treat
a missing value as a number in some matrix tools; that is not copied), the reversed ranges, Origin's tie rules and
spline details, and the exported file's XY layout. Which tolerance `<=` and `>=` use is Argos's choice.

## 7p. Selection and copy in the matrix window (T192, 2026-12-31, not measured)

- A click selects a cell; Shift+click, or a drag from one cell over others, selects the block between them.
  A click on a column number selects the whole column, on a row number the whole row, on the corner above the
  row numbers the whole sheet; Shift+click extends the block from its anchor. A double click still edits.
  The selected cells are filled, and a single cell is framed. Argos's choice, not measured in Origin.
- The selection is kept while its sheet is shown and keeps the sheet's size: switching sheets, an undo or a
  resize that changes the size drops it. It is not saved and has no undo step.
- Ctrl+C and Edit > Copy copy the block. The text has one line per row and a tab between cells; a missing cell is
  `--`. Inside Argos each number has the fewest digits that read back to the same value. On Windows other programs
  get the digits the window shows, with CRLF between the rows; on Linux and macOS they get the full-digit text with
  LF, as the worksheet copy does. Blocks of more than 5,000,000 cells are refused. Paste of matrix cells is not in
  this copy.
- Argos's choices, not measured: the copy's line endings and the refusal of blocks of that size.

## 8. What was not verified, and what is left

- Not run in Origin: Origin's minor-tick, line-label and
  colour-scale-title details; the picture of a contour plot with missing values (only its level range was
  measured, section 6); reversed-axis matrices in plots (their numbers were measured, not their graphs).
- Gridding: what was not compared is listed in section 5b. XYZ Log Gridding is not built.
- Stage 2 (app): the matrix window (cells, column and row headers with coordinates, sheet tabs), menus for matrix
  windows (Matrix, Plot > Contour, Image), dialogs (Set Values, Dimensions, Convert, Plot Details levels tab),
  New > Matrix, explorer type "Matrix", copy and paste of cells.
- Stage 3 (`.opj`): done for name, long name, sheets, size, numbers and X/Y range, read (T471) and written (T472), measured in
  Origin 2016 (`opj-format.md` 13.16), and the Z labels (T473); the X and Y labels and the palettes are neither read nor
  written.

## 7q. Analysis > Mathematics > Custom Filter (T755, 2027-01-01, not measured)

Origin's `filter2`, documented beside Special Filter (7m): the same convolution with a kernel that the user gives. The
documented facts are those of 7m: the filter is centred on each cell and not turned round first, and `filter2`
divides by the weight (the sum of the elements) by default and pads with zeros by default. Map (reflection) and
Repeat are as in 7m.

**Argos's choices**

- **Kernel:** typed in, one row per line or per semicolon, numbers separated by spaces, tabs or commas; or the
  active sheet of another matrix book, copied when OK is pressed. Both sides must be odd, so that one element is
  over the cell, and at most 99; an even side, a row of another length, a text that is not a number or a missing
  number is refused with what to change. The window stays open with the reason.
- **Mapping for a wide kernel:** the padding is applied per row and per column. Repeat: the border cell repeats
  outward. Map: the cells mirror at the border (... c b a | a b c d | d c b ...), so a kernel wider than the matrix
  reads the mirror again and again. The documented fact of 7m (the immediate neighbours repeat and cells further in
  reflect) is taken as the rule; it is inferred, not measured.
- **Divisor:** the sum of the elements, when `Divide by the sum of the filter` is on (the default). A sum of 0, or
  one that is only rounding (no more than 1e-12 of the elements' absolute sum), is not divided by.
- **Limit:** the elements times the cells of the matrix may not exceed 1 000 million multiplications; a larger filter
  over a larger matrix is refused with a message, so that one press cannot hang the program. Argos's choice, not
  measured in Origin. The number is an estimate: one debug-build run took about 4 s for 89 million multiplications
  (loading and saving included), so the limit would take about three quarters of a minute there (scaled from that
  run); a release build is expected to take some seconds (not measured here).
  Ordinary filters are far below it: an 11 x 11 filter over 1000 x 1100 cells is 133 million.
- **Missing cells:** as in 7m: a missing cell under any element, also under an element of 0, gives a missing cell.
- **Output:** a new matrix book "Custom Filter of MBookN" whose sheet is named "Custom Filter", or the input matrix
  itself. The size, ranges and labels are the input's. One undo step ("Custom Filter"). The result is ordinary
  numbers, so saving needs nothing new.
- **Menu:** Analysis > Mathematics > Custom Filter... (letter C) in the matrix window, below Special Filter. Not in
  the workbook and graph menus, where it would only be grey. The command line, the window and the menu give the same
  numbers (tests `matrix_filter::custom_tests`, `matrix_custom_filter`, `custom_filter_takes_a_typed_kernel_or_the_sheet_of_another_matrix`).
- **Reference of the test table:** the 3 x 4 input and the 3 x 5 kernel of `custom_filter_matches_the_reference_table`
  were checked with a naive loop in Python, not with Origin. Not measured in Origin.
