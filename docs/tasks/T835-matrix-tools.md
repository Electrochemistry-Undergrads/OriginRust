# T835: Matrix tools: 2D Volume Integrate, Replace, 2D Interpolate/Extrapolate, export as ASCII

**Status:** done 2026-12-26 (cloud session, `claude/sleepy-brown-d0b0im`), not measured in Origin: matrices spec 7o. Left out as the brief says (see "Left out").
Size: M

## Goal

A matrix window gets four tools of Origin that Argos lacks, in the app and in `argos matrix`. Nothing here is measured in
Origin: every fact comes from OriginLab's help or is Argos's choice. Say "not measured" in the docs.

## Origin facts (each with its source)

Integrate (docs.originlab.com/origin-help/math-2d-volume-integ/ and /x-function/ref/integ2pro/)
- Menu "Analysis: Mathematics: 2D Volume Integrate". Volume between the plane Z = 0 and the matrix surface.
- For every cell between 4 neighbouring points: (z[i][j] + z[i][j+1] + z[i+1][j] + z[i+1][j+1]) / 4 * dx * dy, summed over
  i = 0..rows-2 and j = 0..cols-2. dx, dy = column and row spacing. z = matrix value; z below 0 counts negative.
- One option, "Interpolate for Missing Value" (`missing`, default 0); help text: "Trim missing values if this parameter is
  true". One output, the integral, shown in the Results Log.

Replace (docs.originlab.com/x-function/ref/mreplace/)
- Menu "Edit: Replace". Condition (`cond`, default eq): `eq` =, `lt` <, `le` <=, `gt` >, `ge` >=, `ne` <>.
- "Find What (-- for Missing Value)", "Replace With". "Absolute Error", default 0.01: values closer than this are equal;
  not used for >, <, <>.
- "Use Absolute Value in Condition" (off), "Keep Sign if Condition True" (off), "Set as Missing if Condition False" (off).
- Output Matrix default: the input itself.

2D Interpolate (docs.originlab.com/origin-help/math-2d-inter-extrapolate/ and /x-function/ref/minterp2/)
- Menu "Analysis: Mathematics: 2D Interpolate/Extrapolate". Methods Nearest, Bilinear, Bicubic Convolution, Spline
  (default), Biquadratic, Bicubic Lagrange. Spline = bicubic B-spline (the help points to NAG e02dec).
- Number of Cols, Number of Rows (auto), First/Last X, First/Last Y (auto), output a new matrix.
- "Missing Value Pretreatment": Skip, or Renka-Cline.

Export (docs.originlab.com/x-function/ref/expmatasc/)
- Menu "File: Export: ASCII...". File types .dat (default), .txt, .csv. Separator: Tab (default), comma, space,
  comma+Tab, comma+space; for .csv comma (default) or semicolon.
- Full precision (on). Missing values as "--" (on). Export XY Coordinates (off).

## Argos's choices (the help does not say)

- Integrate: dx = |x_to - x_from| / (cols - 1), dy likewise (a reversed range does not change the sign). A cell with any
  missing corner is left out, and the message says how many were left out. No "Interpolate for Missing Value" option.
  Fewer than 2 rows or 2 columns, or no complete cell: error.
- Replace: only the active sheet (no "Look In"). "Equal" means |v - find| < tol (strict; tol 0 means v == find).
  `le`: v < find or equal; `ge`: v > find or equal; `ne`: v != find exactly. With "absolute value", |v| is compared with
  find as typed. "Keep sign": the new value is -replace where the old value is negative, else replace. A missing cell
  matches only `eq` with find "--"; `ne` with find "--" matches every number. A missing cell that does not match stays
  missing. "Replace With" may also be "--". Result written in place as one undo step; report the number of cells found.
- Interpolate: methods Nearest, Bilinear, Spline only. Default size = input size, default ranges = input ranges.
  Spline = tensor product of cubic splines with not-a-knot ends (3 points along a direction: parabola; 2: line;
  1: constant). Outside the input range Bilinear and Spline continue the end piece; Nearest takes the edge. Nearest at a
  tie takes the higher index. Missing values: Spline refuses ("fill them first"); Nearest and Bilinear give a missing
  result wherever a cell they use is missing (Bilinear: any of the 4 neighbours, also with weight 0). Output: a new
  matrix book, long name "Interpolation of <book>", Z label (and X, Y labels) copied.
- Export: one line per matrix row, first row first. With XY coordinates: first line = one missing-value corner ("--") then
  the X values; every other line = Y value then the values. No label rows. A semicolon .csv writes decimal commas (as the
  worksheet writer does).

## Where

- New `crates/core/src/matrix_tools.rs` (declare in `lib.rs`): `volume(&MatrixSheet) -> Result<(f64, usize), MatrixError>`
  (value, cells left out), `replace(&MatrixSheet, &ReplaceOptions) -> (MatrixSheet, usize)`,
  `interpolate(&MatrixSheet, &InterpolateOptions) -> Result<MatrixSheet, MatrixError>`. Coordinates: `x_at`, `y_at` in
  `matrix.rs`. New sheets: `MatrixSheet::like` / `from_values`.
- `crates/core/src/matrix_project.rs`: add `MatrixOp::Replace(ReplaceOptions)` (label "Replace Values"; copy how
  `SpecialFilter` is handled, also in `apply`) and `Project::matrix_interpolate(book, sheet, &opts)` (copy
  `matrix_inverse`, using `adopt_matrix_book`).
- Splines: `argos_calc::interp1` with `InterpOptions { method: InterpMethod::CubicSpline, .. }` (defaults are not-a-knot
  and extrapolate), first along every row, then along every column of that result. For 1 point just repeat it. interp1
  silently drops NaN, so check for missing values first. Linear can use the same function for complete data but must be
  written by hand for the missing-value rule.
- Export: build the worksheet with `matrix_convert::matrix_to_worksheet` and `M2wMethod::Direct` (with coordinates:
  `XyLayout::XAcrossColumns`, `LabelSource::FirstRow`, `coords_in_first_column: true`, as `to_sheet` in
  `crates/cli/src/matrix.rs` does) WITHOUT adding it to the project, then `argos_io::export::write_delimited` with
  `AsciiExportOptions { long_names: false, units: false, comments: false, separator, csv, .. }`. Put this in
  `crates/ops/src/tabular.rs` next to `write_sheet`, so CLI and app share it. Check the output really is as above.
- App menus, `crates/app/src/menus.rs`: add `MatrixCmd::{Integrate, Replace, Interpolate, ExportAscii}`. Matrix window:
  `Analysis > Mathematics` gets "2D Volume Integrate" and "2D Interpolate/Extrapolate..." (near line 1266); the `matrix_menu()`
  gets "Replace..." (Origin has it under Edit; Argos's matrix window has no Edit menu); `File > Export` of a matrix window
  gets "Matrix as ASCII..." (`file_menu`, near line 1533, only for `WindowKind::Matrix`). Tests near line 5468 require
  distinct Alt letters in every menu.
- App run: `matrix_cmd` in `crates/app/src/app.rs` (near line 8570; search `fn matrix_cmd`). Integrate runs at once and
  reports with `self.say("Volume under MBook1: <value>")` (this also goes to the log; show 10 significant digits).
- Dialogs: `crates/app/src/dialogs/matrix_ops.rs`: add `Form::Replace {..}`, `Form::Interpolate {..}` (fill size and
  ranges from the sheet in `MatrixOpDialog::new`, as `Dimensions` does), `Form::ExportAscii {..}`; extend `title`, `op`,
  `run`, `show`. Buttons exist already (`push_button`). For export, OK must open a save window: copy
  `dialogs/export_sheet.rs` (it uses `crate::file_dialog::FileDialog`, filters dat/txt/csv).
- CLI: `crates/ops/src/args.rs` (`enum MatrixAction`, near line 2975; copy `MatrixFilterArgs`) and
  `crates/cli/src/matrix.rs`:
  - `argos matrix integrate PROJECT [--matrix --sheet]` prints `volume  <value>` and `cells left out  <n>`.
  - `argos matrix replace PROJECT --condition eq|lt|le|gt|ge|ne --find N|-- --replace N|-- [--tolerance 0.01]
    [--absolute] [--keep-sign] [--else-missing] [-o FILE]` (negative numbers need `allow_hyphen_values`).
  - `argos matrix interpolate PROJECT [--method nearest|bilinear|spline] [--cols N] [--rows N] [--x-range A:B]
    [--y-range A:B] [-o FILE]`.
  - `argos matrix export PROJECT -o out.dat [--separator tab|comma|space|semicolon...] [--xy]`.
- MCP: there is no matrix tool in `crates/mcp`; add none. `.argos` saving: no new model fields.

## Steps

1. Core functions with unit or `crates/core/tests/it/matrix_tools.rs` tests (add `mod matrix_tools;` to `main.rs`).
2. CLI and its test in `crates/cli/tests/it/matrix.rs`.
3. Menus, dialogs, UI test `crates/app/src/app/ui_tests/matrix_tools.rs` (add `mod` near line 76 of `ui_tests.rs`;
   copy the style of `matrix_special_filter.rs`: `menu_path`, `click`, `settle`; check one undo step).
4. Docs: new section "7o" in `docs/spec/matrices.md` (facts and choices above, "not measured"); parity rows "Matrix
   operations" and "Other exports" in `docs/spec/feature-parity.md`; section 7 (command line).

## Tests and reference numbers

A. Volume. (1) 3 rows x 4 cols, X 0..3, Y 0..2, rows [1,2,4,7], [2,3,5,8], [5,6,8,11]: volume 29 exactly
(scipy.integrate.trapezoid twice). Same with X range 3..0: still 29. With the first value missing: 27, one cell left out.
(2) 4 rows x 5 cols, X 1..10, Y 1..10, values `sin(i)+cos(j)+10`: 806.1363310 (scipy trapezoid), tolerance 1e-9 relative.

B. Interpolate. Input 4 rows x 5 cols, X 0..4, Y 0..3, values `sin(x)+0.5*y^2+0.1*x*y`; output 4 cols x 3 rows, same
ranges (columns at 0, 4/3, 8/3, 4; rows at 0, 1.5, 3). Computed with scipy (`RectBivariateSpline(s=0)`,
`RegularGridInterpolator`), rows from first to last:
- Spline: [0, 0.9626088883, 0.4559613570, -0.7568024953], [1.1250000000, 2.2876088883, 1.9809613570, 0.9681975047],
  [4.5000000000, 5.8626088883, 5.7559613570, 4.9431975047]
- Bilinear: [0, 0.8640797988, 0.3971791476, -0.7568024953], [1.2500000000, 2.3140797988, 2.0471791476, 1.0931975047],
  [4.5000000000, 5.7640797988, 5.6971791476, 4.9431975047]
- Nearest: [0, 0.8414709848, 0.1411200081, -0.7568024953], [2.0000000000, 3.0414709848, 2.7411200081, 2.0431975047],
  (the tie at y = 1.5 takes y = 2) [4.5000000000, 5.6414709848, 5.5411200081, 4.9431975047]
Also: the same size and ranges give the input back (all three methods); spline with a missing value is refused.

C. Replace on 2 rows x 3 cols [-3, -1, 0], [1, 2.005, --] (each case from this input):
- eq 2, replace 9 (tol 0.01): only 2.005 becomes 9.
- gt 1.5, replace 10, absolute, keep sign: [-10, -1, 0], [1, 10, --].
- ne 0, replace 1, else missing: [1, 1, --], [1, 1, --].
- eq "--", replace 7: the last cell becomes 7, the others stay.

D. Export of the 3x4 matrix of A(1): default = 3 lines "1\t2\t4\t7" ...; with XY: first line "--\t0\t1\t2\t3", second
"0\t1\t2\t4\t7". Check exact number text against what `write_delimited` gives for numbers. A missing value is "--".

## Done when

Tests A to D pass, the menus work on a matrix window, `python3 tools/check.py push` and `wait` end with `ok merged`.

## Don't

- Do not change `worksheet` export behaviour, `interp1`, or the measured expand/shrink code.
- Do not write "measured" or "as Origin 2016" for anything in this task.

## Not measured

All numbers and edge rules: missing values (Origin has a known habit of treating a missing value as a number next to 0 in
some matrix tools; not copied), reversed ranges, Origin's spline and tie rules, the exported file's XY layout, which
value `le`/`ge` use the tolerance on.

## Left out

- minterp2 methods Bicubic Convolution, Biquadratic, Bicubic Lagrange, and the Renka-Cline pretreatment: the help does not
  give the windows and edge rules; they need Origin to check.
- "Interpolate for Missing Value" of integ2: the help does not say how.
- "Look In" scopes of mreplace (several sheets and books): more UI, little use.
- Export encodings other than UTF-8, image export (`expImage`), Matrix Surface Area (`marea`), `Cell(i,j)` in formulas.
- Interpolate Z from XY (`interp2`): a worksheet tool, listed as left by T789.
