# Find X from Y and Find Y from X (standard curves)

T779. Written on 2026-12-23 from OriginLab's published pages, not measured in Origin. Pages: "Finding Y/X from X/Y Standard
Curves" (origin-help/fitref-findval-standardcurve), the Find X/Y sections of the Linear Fit, Polynomial Fit, Linear Fit
with X Error and NLFit dialogs, and quick help FAQ-691 "How to Find X/Y from Fitted Curves in Find X/Y table?" with its
pictures.

After a fit the user types known values into the first column of a sheet, and the values on the fitted curve appear
beside them.

## What Origin's pages say

- **Y from X**: the function at the fitted parameters. Its limits come from the confidence band.
- **X from Y**: a uniform curve is made, the interval that holds the Y is found, and it is halved until the Y is met
  within 1e-8. X is only found for Y values within the range of the source data. "Number of X Columns" gives room for
  more than one solution.
- **95 % limits of X, straight line** (`b` slope, `n` points, `s` residual standard deviation, `Sxx = sum (x - mean x)^2`,
  `t` the two-sided 95 % Student value for `n - 2` degrees of freedom): `x0 -+ t s_x`, with
  - `y0` within the measured range: `s_x = s/b sqrt(1 + 1/n + (y0 - mean y)^2 / (b^2 Sxx))`;
  - `y0` beyond it: `s_x = s/b sqrt(1/n + (mean y)^2 / (b^2 Sxx))`.
  - With weights or a fixed parameter the limits are missing values.
- **95 % limits of X, polynomial and nonlinear fits**: the confidence band is interpolated at the given Y. No limits when
  X or Y is beyond the input data.
- The Linear Fit page has a tick for each table and one for its limits, and no number of columns. The Polynomial Fit and
  NLFit pages also have the number of columns. The page of the linear fit with X error has the two ticks only. The branch
  is off for implicit fits.
- Pictures: the sheets are `FitNLFindXfromY1` and `FitNLFindYfromX1`, after the curve sheet. The columns are
  `Enter Y values:` (Y) and `X Value` (X), or `Enter X values:`, `Y Value`, `95% Lower Confidence Limit of Y Value`,
  `95% Upper Confidence Limit of Y Value`. The computed columns carry the lock of a recalculating result.

## What Argos does

`argos_fit::find_xy` (search and closed forms), `argos_core::fitting::find_xy` (sheets), `FitRequest::find_x` and `find_y`.

- **Gadgets (T779):** the Quick Fit and Quick Sigmoidal Fit gadgets' menus have Find X/Y...: a window with the two tables
  (the same controls as the Fit window's Find X/Y page, both ticked) for the curve the gadget shows for the rows of its range.
  Quick Fit's straight line and polynomials are fitted with the Fit window's default options; the sigmoid function is the
  gadget's own fit, whose covariance is scaled as the Fit window's. The sheets are those of a fit, written on OK as one undo
  step, and keep their curve, so moving the range later changes nothing. The window is Argos's choice, not measured in Origin.
  With no fit in the range the gadget says so and opens nothing. The window's name follows the gadget's function (a change of
  order or function is seen at once), and it closes when the gadget closes or becomes another kind. When the
  range is moved to where there is no fit, the window stays open and OK says so, writing nothing.

- **Sheets**: `<prefix>FindXfromY<n>` and `<prefix>FindYfromX<n>` at the end of the book, with the prefix of the parameter
  sheet (`FitLinear`, `FitPolynomial`, `FitNL`), and the column names and designations above. With more than one X column
  the names are `X Value 1`, `X Value 2`, each followed by its own limits. The units are those of the fitted columns.
- **They keep working**: each sheet is an analysis link (`LinkTool::FindXY`) with the first column as input and
  Recalculate Auto. A value typed, pasted or computed there is answered in the same undo step. The link holds the fitted
  curve, so later changes of the fitted data do not change it (the same as every other result of a fit). It is saved
  in the project; an `.opj` cannot hold it and says so, as for the other links. It has no settings in the operation tree.
- **Y from X**: the function anywhere; limits from the confidence band (`argos_fit::bands`) at 95 %.
- **X from Y, straight line** (Linear Fit): `x0 = mean x + (y0 - mean y)/b`, also beyond the data. The limits are the two
  published forms, with `|b|` so that the lower limit is the smaller one on a falling line. "Within the range" is from the
  smallest to the largest Y of the fitted points. A horizontal line has no X.
- **X from Y, other curves**: 1000 equal steps over the X range of the fitted points. A Y beyond the Y range of the points
  has no X.

Argos's own choices, where the pages say nothing:

- The bisection goes on until X has all its digits. An absolute 1e-8 would be useless for currents of 1e-9 A.
- Solutions are given from the smallest X on.
- The turning points of the curve are located and added to the steps, so a Y just below the top of a peak has its two
  solutions. The Y of the top or bottom itself has one; the curve may miss it by its rounding (8 units in the last place
  of the largest Y of the data). When X spans more than a factor of 100, 1000 steps of equal ratio are added.
- A stretch where the curve equals Y, a jump and a pole are not solutions.
- The limits of X for the other curves are the ends of the stretch around `x0` on which the band holds Y. Where the band
  holds it up to the end of the data, that limit is missing. Near the top of a peak the stretch holds both solutions, and
  both then have the same limits.
- At most 20 X columns.

Note on the straight line beyond the data: the published second form is the one of the X intercept (standard addition,
`y0 = 0`). For another `y0` it does not depend on `y0`, it changes when a constant is added to Y, and it is narrower than the
form used within the range. Argos follows the page and says so in the window.

Window: Analysis > Fitting > (any curve fit), page Find X/Y: two ticks, Number of X Columns (grey for a straight line),
Calculate 95% Confidence Interval (grey with X errors), and a line for values to start with (Argos's own; Origin's window
has none). Command line: `argos fit FILE --find-x Y1,Y2 --find-y X1,X2 [--find-x-columns N] [--find-ci]`. MCP `fit`: `find_x`,
`find_y`, `find_x_columns`, `find_limits`; the reply lists the sheets under `found`.

## Checked

- Straight line: numpy with the formulas above and statsmodels `get_prediction`, for a rising and a falling line, within
  and beyond the data (`crates/core/tests/it/find_xy.rs`).
- Parabola and exponential decay, with and without weights: scipy `curve_fit`, and `brentq` on the curve and on the limits
  of its band.
- The numbers printed in the picture of FAQ-691 (X 1 to 4 of a line) have squared half widths with a constant second
  difference (0.08840 and 0.08839), as a band of a straight line must. The data behind the picture are not printed.

## Not measured

- The order of several solutions, and the names of the columns when there is more than one.
- The limits for weighted polynomial and nonlinear fits: the page names the missing values under Linear Fit only.
- How Origin interpolates the band, and what it gives when the band holds Y up to the end of the data or over the top of a
  peak.
- Whether a falling line has its limits exchanged in Origin.
- Whether the second form is really used for every Y beyond the data.
- The sheet names for the linear and polynomial fits (the page gives the NLFit ones).

## Not offered

- "Number of Y Columns" (for functions with several Y at one X; Argos's fit functions have one).
- Find Z from XY of a surface fit.
- The tables for a line fitted by a transformed axis (Apparent Fit).
- The destination of the sheets (they go to the book of the Y column; Argos has no choice of sheet).
