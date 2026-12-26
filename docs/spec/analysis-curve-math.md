# Curve mathematics: Average/Merge Multiple Curves, Intersect, Polygon Area

Summary: how Argos's three Analysis > Mathematics curve tools behave. **Nothing here was measured in
Origin.** The build machine runs macOS and has no Origin; the rules come from the generally known
mathematics (shoelace formula, segment intersection, linear interpolation) and from the paraphrased
public description of the X-functions `avecurves`, `intersect` and `polyarea`. Every rule that depends on
what Origin does is listed in "Unmeasured" at the end; those are the checks for a run of
`tools/origin-ref` on the Windows machine. This file is written in our own words and does not copy Origin's
help text. Task: `docs/tasks/T22-curve-mathematics.md`.

Code: numerics in `crates/calc/src/curves.rs` (tests with hand-worked values), tools in
`crates/core/src/analysis/curves.rs`, recalculation links in `crates/core/src/analysis_link.rs`, option
controls in `crates/app/src/dialogs/math_curves.rs`, command line in `crates/cli/src/analyze.rs`
(`argos analyze average | intersect | polygon-area`). Menu: Analysis > Mathematics (`ui-command-map.md`);
X-function names in `xfunction-index.md`.

Common rules: a point with a missing or non-finite X or Y is dropped before anything else. The tools work on
the chosen Y columns and the X column each one uses; the row range of the analysis window (all rows, a row
interval, or an X interval) applies to all chosen columns. All three can be run with Recalculate Auto or
Manual (the result follows its input, replaced in place, in the same undo step as the edit).

## 1. Average/Merge Multiple Curves (`avecurves`)

Input: two or more curves. Output, as Origin's (section 4): a new sheet `AverageResult1` with "Averaged X",
"Averaged Y" (comment "Average of B, D", the unit of the first curve) and, when ticked, "Standard Deviation"
(a Y-error column of the mean), "Standard Error", "Count", "Minimum" and "Maximum", all off by default.

Method (T804): **Average** (below) or Merge. Merge joins the points of all curves, one curve after the other,
into "Merged X" and "Merged Y" (comment "Merge of B, D") on a new sheet `MergeResult1`, with Sort X None,
**Ascending** or Descending; points with the same X keep that order. A point with a missing X or Y is left out,
as everywhere in these tools. The sheet and column names are Argos's (Origin's were not measured). OriginLab's
published avecurves page says the Long Name and Unit of the input plots are carried over when they all share them;
the two Merged columns therefore take a unit only when every input has the same one, else none (test
`merged_columns_keep_a_unit_only_when_every_input_has_it`). Not measured.

Choices (defaults in bold, Origin's names):

- Averaged X: Same as Source X (row by row for a shared X, below; otherwise, as Origin 2016 (T729), every X
  value of every curve, sorted, over the whole range and without interpolation: at each X only the curves with a
  point there count, and X values closer than 1e-8 are one X, their mean), Common X Range (evenly spaced over the range every
  curve covers), **Full X Range** (evenly spaced from the smallest start to the largest end, each curve
  continued along its end segments), Custom (evenly spaced from X Minimum to X Maximum, each auto, the end of the
  full range, or typed; the curves continued as in Full X Range; T804), Follow Curve Trace (T804, below), and Argos's
  own: the X values of one chosen curve (counted from 1), or
  `--x any` on the command line (the full range without continuation; a curve counts only where it has data).
- Number of points of the evenly spaced choices: **Auto** (five times the mean number of points per curve,
  at most 1000), or a number.
- Tolerance for Common X Values (Same as Source X, curves that do not share X): **1e-8**, an absolute
  difference, as measured (T729, near X = 3 only). OriginLab's published help gives two other rules: the user guide
  a relative one, |X1 - X2| / (|X1| + |X2|) < tolerance, the X-Function page abs(X1 - X2). Argos keeps the
  absolute one (T804).
- SD times 2 and SD times 3 columns (off; T804): two and three times the standard deviation.
- Interpolation: **linear**, cubic spline, B-Spline (T804), Akima spline (Argos's own; the same interpolators as
  Interpolate/Extrapolate;
  splines continue their end cubic in Full X Range and are missing outside a curve's range otherwise). The cubic
  spline is a natural spline, as Origin 2016's Spline (`interp:=1`) is (measured T729: y = x^2 on 0..5 averaged
  with 10 - x on 1..6 over the full range 0..6 in 13 points gave 4.92105263157895 at 0.5, 17.0789473684211 at 5.5
  and 19 at 6: the natural spline through the curve's own points, continued past its end by its end cubic; a
  not-a-knot spline gives 4.875 and a straight continuation 17.105). The common range gives the same values at its points,
  and y = x^3 with the same line matched to 1e-12 as well (`re-workspace/scratch/t729/cm3.out.txt`, script
  `tools/origin-ref/curvemath-suite5.lines.txt`). Origin's B-Spline (`interp:=2`) gave, for the y = x^2 case,
  4.875 at 0.5 (exact inside the curve) and 17 at 5.5 (the curve continued along a straight line). Argos's B-Spline
  is the B-Spline of Interpolate/Extrapolate with its automatic smoothing factor (analysis-tools.md 5), which
  continues with a straight line through the two nearest points; it gives both numbers (T804). It needs four
  different X values in each curve. Only those two values were measured for `avecurves` itself. `extrap:=` was refused by Origin 2016's `avecurves` (the call returned false).
  After a run the result sheet is the active one, so a second call with `iy:=((1,2),(3,4))` reads that sheet's
  columns; the probes name the sheet (`[Book1]Sheet1!(1,2)`).
- Standard deviation: the sample standard deviation (divisor n - 1), missing where fewer than two curves
  contribute; the standard error is SD / sqrt(n). Mean and SD ignore curves that have no value at that X.

**Follow Curve Trace** (T804, for cyclic data such as voltammograms): each curve is resampled along its own path
at the same number of points (Number of Points, or the Auto rule above) with Trace Interpolation
(analysis-tools.md 16: Linear, Spline or B-Spline, its cleaning of equal neighbours included), then X and Y are
averaged point by point; SD, N, minimum and maximum are those of Y. The curves must start at corresponding
places and run the same way round; nothing is rotated or reversed. Because of that cleaning, neighbouring points
with the same X or the same Y become one point, so a flat start or end is shortened and a constant curve is
refused; a note names each curve whose first or last point moved. Whether `avecurves` cleans the curves like
this is not measured. At most 10,000,000 points can be asked for, here and for evenly spaced X. Akima is refused. Follows the published help
("a new curve whose shape is similar to that of the input curves"); the numbers were not measured.

No Extrapolation (newer versions' `extrap`) is not offered: the help offers it only for Same as Source X and
Common X Range, where it cannot change a Common X Range result, what it does in Same as Source X is not said, and
Origin 2016 refused the argument (T729).

Special case, the usual one for repeated scans: if the curves share their X column, they are averaged row by
row in their original order with no interpolation, and the X values may then turn back (a whole cyclic sweep
in one column works). Whether X is shared is decided from the X values as they are in the sheet, row by row: at
each row the curves that have that row must agree on X. A curve with a missing Y at a row, or a column that
ends early, does not hide the shared X; it just has no value at that row, so the count there is lower. Rows
where no curve has an X or a Y are left out.

Otherwise each curve is made increasing in X: a decreasing curve is reversed, and a curve whose X goes up and
then down is sorted by X, as Origin does (measured in Origin 2016 on 2026-11-21, T325,
`re-workspace/scratch/t322/av.lines.txt`: X 0, 1, 2, 3, 2, 1, 0 with Y 0 to 6 against a flat 1 gave the mean
2 at X 0, 1, 2, 3, so the turning curve counted 3 at each X, the mean of its points there). Equal X values
then become their mean. (Before T325 such a curve was refused.) Fewer than two curves, a curve
with fewer than two different X values, curves with no common X (intersection range), a missing reference
curve and fewer than two points are refused with a message.

## 2. Intersect (`intersect`)

Input: exactly two curves (anything else is refused). Each is a polyline through its points in row order; the
curves need not be functions of X, so the forward and reverse sweep of a cyclic voltammogram, or a curve and a
reference, work.

Output: X of each meeting point (long name "Intersection X (name of the X column)") and Y (long name
"Intersection Y (name of the first curve)"), in order along the first curve. The note says how many points were
found, or that the curves do not meet. All pairs of segments are tested (cost: product of the lengths, with a
bounding-box rejection first).

- Crossing: the first curve passes from one side of the second to the other. Listed always.
- Touching: the curves meet but the first does not pass to the other side, including the two ends of a stretch
  where they coincide (a coincident stretch is reported by its two ends only, however many vertices lie inside it, and whatever
  happens after it). Listed only
  when "also list the points where the curves touch without crossing" is on; a third column "Type" then says
  Crossing or Touching.
- A meeting point that is a vertex of either curve is reported once.
- Parallel and disjoint curves give no points and no error.

## 3. Polygon Area (`polyarea`)

Input: one or more curves; each is taken as a closed polygon, the last point joined to the first (a last point
equal to the first is not counted twice). One or two points, or points on a line, have the area 0, as Origin's
`polyarea` gives (T729); a column with no point that has numbers refuses the whole run, with a message that names
that column (no partial table). Origin's `polyarea` takes one curve: given several ranges it returned the area of
the first; Argos's table with a row per curve is its own.

Output: a table with one row per input column: `Area` (absolute value), `Signed area` (positive when the curve
runs counterclockwise with Y up), `Centroid X`, `Centroid Y`, `Perimeter` (length of the closed boundary),
`Self-intersecting` (0 or 1) and `Points`. Units: area is the Y unit times the X unit; centroid and perimeter
use X and Y units. The centroid is missing when the signed area is zero (also for a figure eight whose lobes
cancel).

Formula: signed area = 1/2 times the sum of (x_i y_(i+1) - x_(i+1) y_i) around the closed list; the centroid is
the sum of (x_i + x_(i+1)) times that cross term over 6 times the signed area, and the same with y. Sums are
taken relative to the first point to keep precision. For a polygon that crosses itself the parts that run the
other way count as negative, so the area is not the total enclosed; a note says so.

## 4. Measured in Origin (2026-11-13)

Runs of `avecurves`, `intersect` and `polyarea` through `tools/origin-ref/run-labtalk-lines.ps1`
(`re-workspace/scratch/curvemath2/cm*.lines.txt` and `.out.txt`).

Average Multiple Curves (`avecurves`):

- Default Averaged X is Full X Range: evenly spaced X from the smallest start to the largest end of all
  curves, each curve continued past its ends by the straight line of its end segment, so every curve
  counts at every X (a curve 0..5 with y = 2x and a flat curve 0.5..6.5 gave, at X = 6.5, a mean of 7
  from 13 and 1). Common X Range spaces the X values over the range every curve covers. Same as Source
  X with curves of different X (measured T729, `re-workspace/scratch/t729/cm1.out.txt`, script
  `tools/origin-ref/curvemath-suite4.lines.txt`; an earlier run of 2026-11-13 was refused): X 0..4 and
  0.5..4.5 gave all ten X values, each with the one curve that has a point there (Count 1, no interpolation),
  from 0 to 4.5; X 3 and 3.0000000001 of two curves became one row at X 3.00000000005 with Count 2.
- Auto number of points: five times the mean number of points per curve, rounded down, at most 1000
  (3 and 3 points gave 15, 7 and 20 gave 65, 6 and 7 gave 30, 1000 and 400 gave 1000, three curves of 250
  gave 1000). Curves with exactly the same X are also regridded (6 and 6 points gave 30 rows).
- The standard deviation uses n - 1; the standard error is SD / sqrt(n).
- Output: a new sheet `AverageResult1` in the input book with "Averaged X", "Averaged Y" (comment "Average
  of B, D"), and when ticked "Standard Deviation", "Standard Error", "Count", "Minimum", "Maximum"; all five
  are off by default.

Argos copies these (`CommonX::Auto`, `XRange::Full`, `AverageSpec` with Origin's names and defaults);
Argos's row-by-row average of a shared X is offered as Same as Source X, and Argos keeps its extra choices
(the X values of one curve; any curve's range without continuation, `--x any`).

Intersect (`intersect`, Method Linear, Sampling Points 1000):

- A crossing is found exactly (curves y = 0, 3, 0, 3 and the line from (0, 3) to (3, 0) gave X = 0.75, 1.5,
  2.25, in increasing X, the same with the curves swapped).
- A touch that does not fall on one of the 1000 sample points is not reported: a zigzag 0, 2, 0, 2, 0 on X
  0..4 against y = 2 gave nothing, against y = 0 gave only its two ends (0, 0) and (4, 0) and not the valley
  at X = 2. Argos reports no touching point unless asked, so it gives nothing in the first case and nothing
  in the second (Origin's two end points are not copied).
- Output columns "Intersection X1" (X) and "Intersection Y1" (Y) at the end of the input sheet, without
  comments; a second run adds "Intersection X2" and "Intersection Y2" (measured again on 2026-11-21, T322,
  `re-workspace/scratch/t322`). Argos writes them there since T322 for the default output (Next to Input);
  "New sheet" in the window's Output and the touching-points option (which adds a text Type column) still
  write a new sheet.
- `polyarea` writes nothing to the sheet: its result is a number (`polyarea.area` read 12 for the 4 x 3
  rectangle). Measured T729 (`area:=` output): one point 0, two points 0, three points on a line 0, the rectangle
  with one Y missing 6 (the point is left out), the ranges `((1,2),(5,6))` 12 (the first range only). Argos's table of area, centroid and perimeter on a result sheet is its own addition.

Polygon Area (`polyarea`, Area Type Mathematical Area or Absolute Area (default)):

- Mathematical area is the signed shoelace area: +12 for (0,0) (4,0) (4,3) (0,3), -12 for the same
  rectangle clockwise; a last point equal to the first changes nothing. Absolute area is the size of the
  signed area, so a bow-tie (0,0) (2,2) (2,0) (0,2) gives 0 for both. Argos's Area is the absolute and its
  Signed Area the mathematical value, as measured.

## Unmeasured

Each item is what Origin has to be asked; Argos's current choice is stated above.

1-6. Average: measured, see section 4 (Same as Source X with X values that are not shared, and the spline next to
   a curve's end: T729; an X that turns back is sorted, T325). Still open: B-Spline on noisy curves, Custom's auto
   ends, Follow Curve Trace's numbers, its Number of Points and whether it merges equal neighbours, the names of the Merge and SD times 2, 3 columns,
   whether Merge keeps points with a missing Y, and the tolerance away from X = 3.
7. Intersect: more or fewer than two input curves (Origin may accept a reference curve or a range of several);
   (measured T722, `re-workspace/scratch/intersect-touch`: Origin lists the points by X from the smallest up, also
   for a curve whose X falls; it leaves out a touch such as a peak on the other curve, but lists an end of a curve
   that lies on the other; a crossing at a vertex of both curves comes once; a coincident stretch comes out as a
   point at every one of its sample points, 4/999 apart over 0..4, which shows that Origin intersects the curves on
   an interpolation grid. Argos now lists by X when the first curve's X runs one way and lists the ends that lie on
   the other curve; it keeps the stretch's two ends, and its own order along the first curve for curves that turn
   back, such as cyclic voltammograms.)
8-9. Intersect output names and Polygon Area sign and self-crossing rule: measured, section 4. Still open:
   whether Origin reports a centroid and perimeter (its X-Function outputs only the area).
10. Polygon Area: measured T729 (section 4): fewer than three points give 0, several ranges give the first.
11. How Recalculate (Auto, Manual) treats these tools in Origin, and whether results go to a new sheet or next
    to the input by default.
12. The dialog layout and wording (ours is the shared analysis window frame with the options of each tool).

## Origin's X-Function interfaces (read 2026-11-13)

Read from the interface lists of Origin's X-Function files with `tools/origin-ref/xf-args.py` (names,
labels, defaults and choices only; the numbers of these tools are still to be measured):

- `avecurves`: Method Average (default) or Concatenate; Averaged X Same as Source X, Common X Range,
  Full X Range (the stored default), Custom or Follow Curve Trace; Tolerance for Common X Values 1e-8;
  Number of Points, X Minimum and X Maximum auto; Interpolate Linear (default), Spline or B-Spline; Sort X
  None, Ascending (default) or Descending; optional Std Dev, Std Err, N, Minimum, Maximum, SD times 2
  and SD times 3 columns (all off).
- `intersect`: two XY ranges; Method Linear (default), Cubic Spline or Cubic B-Spline; Sampling Points
  1000; the intersection points go to new X and Y columns.
- `levelcrossing` (Data Manipulation): Crossing Level 0; outputs the crossing X values, directions, X
  indices and Y crossing values; Nearest Type Any (default), Left or Right; Duration Points 1.
- `polyarea` has no argument list in its file that the script can read.
