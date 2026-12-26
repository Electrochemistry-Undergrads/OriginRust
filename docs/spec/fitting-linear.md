# Linear and polynomial fitting

Behavior of `argos_fit::linear` (`fit_linear`, `fit_polynomial`), including weighting,
parameter constraints, report statistics and regression-test tolerances.

## Reference checks

The reference checks cover straight-line and polynomial fitting, fixed parameters, weights
and report statistics. The relevant reference commands are:

| Source | What it gives |
| --- | --- |
| `fitlr` (straight line; options `fixint`/`intercept`, `fixslope`/`slope`) | intercept `a`, slope `b`, their errors `aerr`, `berr`, Pearson's `r`, point count |
| `fitpoly` (polynomial of any order; `fixint`/`intercept`) | coefficients and errors as vectors, `RSqCOD`, `AdjRSq`, point count |
| `nlbegin`, `nlfit`, `nlend output:=1` with the built-in `Line` and `Poly4` functions, and the tree variable (`ChiSqr`, `SSR`, `COD`, `r`, `Dof`) | the full report sheet: value, standard error, t, Prob>|t|, dependency, points, degrees of freedom, reduced chi-square, residual sum of squares, R-square, adjusted R-square, ANOVA; supports instrumental and statistical weights |

The straight-line and polynomial numbers from the three sources agree with each other and with a
plain weighted least-squares solution to 1e-9 or better wherever the problem is well conditioned.
The values are stored in `crates/fit/tests/fixtures/linear_origin.rs` (generated from the raw
dumps; raw dumps stay in the git-ignored scratch folder) and compared in
`crates/fit/tests/it/origin_linear.rs`. Tolerances: 1e-9 relative for `fitlr` and `fitpoly`, 1e-6
relative for the `nlfit` report (its iteration stops at a tolerance of 1e-9).

The test inputs: a noisy line (`2 + 0.5 x + 0.3 sin 3x`, x = 1..10), a line through the origin,
fixed intercept and fixed slope on the noisy line, instrumental weights (`err = 0.1 + 0.05 x`),
statistical weights, the noisy line with a missing x and a missing y, x from 100000 to 100010, a
noisy cubic (x = 0..11) fitted with orders 2 to 5, an exact line, a ninth-order fit of
`exp(x) + 0.01 cos 11x` on 21 points, and a second-order fit with the intercept fixed at 1.

## Definitions (all confirmed against the sources above unless marked)

Let `n` be the number of usable points, `p` the number of free parameters, `w_i` the weights
(1 when unweighted), `rss = sum w_i (y_i - f(x_i))^2`.

- **Missing values.** A point with NaN in x, y or its weight is dropped. `n_points` counts the
  rest; `fitted` and `residuals` have the length of the input, NaN at dropped points. (Origin:
  point count and degrees of freedom checked with missing x and y.)
- **Degrees of freedom** `n - p`; a held-fixed parameter is not counted in `p`.
- **Weights.** "Instrumental" uses `w = 1 / err^2` from a y-error column; "Statistical" uses
  `w = 1 / |y|` (checked with a negative y: Origin's result equals the `1/|y|` fit; for positive y
  this is the usual `1/y`); "Direct" uses the given weights. A zero or infinite weight
  (error of zero, statistical weight of a zero y) makes Origin's fit fail (status -204 and -205
  respectively) and `fit_*` returns an error too. A missing (NaN) weight drops the point.
  "Direct" weighting is not offered by the `nlbegin` option used here; it was compared through the library
  functions (below).
- **Standard errors** are `sqrt(diag(C))` with `C = (X'WX)^-1 * rss / (n - p)`: the errors are
  scaled by the reduced chi-square, also when instrumental weights are given (verified on the
  weighted fit: the unscaled values would be 1.8 times larger). `scale_errors_by_reduced_chi_sqr =
  false` drops the factor; `LROptions.UseReducedChiSq = 0` of `ocmath_linear_fit` and
  `ocmath_polynomial_fit` does the same (measured, below).
- **t-value** `value / error`; **Prob>|t|** is the two-sided probability with `n - p` degrees of
  freedom (verified against the `nlfit` report to 1e-6).
- **Confidence limits** `value +- t_crit * error`, with `t_crit` the two-sided critical value at
  the chosen level (default 0.95). Measured with the library functions at 50, 90, 95, 99 and 99.9 %. Origin's
  own `t_crit` is less accurate than Argos's (8 degrees of freedom, 95 %: 2.30600295 against the exact
  2.30600414; 3.6e-5 off at 4 degrees of freedom), so the half width is compared to 1e-5 to 5e-5.
- **R-square (COD)** `1 - rss / tss`, **adjusted** `1 - (rss / (n - p)) / (tss / total_df)`.
  - All parameters free: `tss` is the sum about the weighted mean of y,
    `sum w (y - ybar_w)^2`, `ybar_w = sum w y / sum w`; `total_df = n - 1`. Verified for
    unweighted, weighted and polynomial fits (adjusted value equals the usual
    `1 - (1 - R2)(n - 1)/(n - p - 1)`).
  - **Intercept held fixed (at any value, not only zero):** `tss = sum w y^2`, the total about
    zero (not about the fixed intercept), and `total_df = n`. Verified with the intercept
    fixed at 0 and at 1.5 (straight line) and at 1 (second-order polynomial). This makes R-square
    for a fit through the origin much larger than the corrected definition would give
    (0.99924 against 0.99654 on the test data).
  - **Slope held fixed:** `tss` about the weighted mean, as for a free fit; verified through
    Pearson's r (below). The adjusted R-square for this case was not available from Origin and is
    computed with the same formula (`total_df = n - 1`, error degrees of freedom `n - 1`).
- **Pearson's r** (straight line only): the square root of R-square with the sign of the slope.
  For a free line this is the ordinary correlation coefficient. With the intercept held fixed,
  Origin's `fitlr` returns `sqrt` of the uncorrected R-square above (for the intercept at 0 this
  is `sum xy / sqrt(sum x^2 sum y^2)`); with the slope held fixed it returns the square root of
  the corrected R-square. Weighted fits: the `nlfit` `r` equals `sqrt(COD)` of the weighted
  R-square. If R-square would be negative, Origin leaves it and r blank (below).
- **ANOVA.** Error row: `df = n - p`, `SS = rss`, `MS = rss / (n - p)`. Total row: `SS = tss`,
  `df = total_df` as above. Model row: `SS = tss - rss`, `df = total_df - (n - p)`, which is the
  number of free parameters other than a free intercept; `MS = SS / df`, `F = MS(model) /
  MS(error)`, `Prob>F` from the F distribution. For a free straight line `F` equals the square
  of the slope's t-value. The `nlfit` report shows the uncorrected model and total rows instead
  (model df equals the number of parameters); its error row and corrected total row agree with
  ours to 1e-6, which is what the tests compare, and the model row and `F` are derived from them
  in the test. **Not verified:** the Linear Fit dialog's own ANOVA table was not seen. With a
  fixed slope the model has no degrees of freedom and `F`, `Prob>F` are NaN. The unused
  `uncorrected_total_ss` field is NaN.
- **Dependency** is not filled in for linear fits (NaN). Origin's `nlfit` report shows it for
  the same fit (0.7857 for the noisy line), which can be computed from the covariance matrix if a
  later screen wants it.
- **Exact data.** On a perfect line Origin returns standard errors of exactly 0, `r` = 1 and a
  fit status of "Succeeded(101)". So do we since T762: a residual sum of squares counts as 0 up to
  `sum w (2 eps L)^2 + (64 eps)^2 TSS`, with `L` the size of y plus what the rounding of x moves the curve
  by. A coefficient that is then no more than rounding is 0 and has no t and p; the others have p = 0, and F
  is infinite with p = 0. This holds for the line, the polynomials, the multiple regression, the line with X
  errors, the best subsets, the circle and ellipse fits and a nonlinear fit that reaches the last digits (in
  practice a line). What Origin prints for t, p and F was not recorded.
- **No degrees of freedom** (as many parameters as points). Origin returns zero errors and blank
  probabilities (`nlfit`, status 102) or leaves the errors unset (`fitlr`, `fitpoly`). We return
  NaN for errors, t, probability and confidence limits, NaN for adjusted R-square and a warning.

## Numerics

- The weighted design matrix is decomposed by QR; there are no normal equations. If the R factor
  has a diagonal entry below 1e-13 of the largest, the fit is reported as singular (for example
  all x equal).
- With every coefficient free, the basis is `u^k`, `u = (x - mean_w) / spread`, which stays exact
  to rounding for x near 1e5. The coefficients are converted to powers of x for the report. The
  converted coefficients and their errors suffer cancellation when `mean / spread` is large;
  fitted values and the residual sum of squares are evaluated in the `u` basis and do not.
- The fitted curve that the app and `argos fit` draw (the `FitCurve` sheet and the graph line) is
  evaluated in that solved basis too, through `fit_linear_with_curve` and
  `fit_polynomial_with_curve`, which return a `FittedCurve` next to the report. Evaluating the
  converted coefficients with Horner's rule instead was off by 16 times the y scale for x = 1e5..1e5+19
  and order 5. The reported coefficients are unchanged.
- With a fixed coefficient the free powers of `x / max|x|` are used.
- Badly scaled x (100000 to 100010): for the straight line our numbers equal Origin's to 1e-7 or
  better. For a second-order fit on the same data **Origin itself is inaccurate**: an exact
  rational-arithmetic solution gives R-square 0.9001044458823787, ours 0.90010444588238 (1e-14),
  Origin's `fitpoly` 0.9001044512709 (6e-9 off), and Origin's coefficients differ from the exact
  ones in the seventh digit. The test compares ours with the exact value and with Origin to 1e-7.
- Ninth-order polynomial on 21 points in [-1, 1]: the test accepts coefficient differences of 1e-6 of the
  error estimate, errors to 1e-6 relative and R-square to 1e-9 (the observed differences were
  not recorded more finely; they are below these limits).
- Orders 1 to 9 are supported; any higher order works if there are enough points and the
  problem is not singular. Orders 9 to 14 were compared with `ocmath_polynomial_fit` (30 points on [-1, 1]):
  2e-5, and 5e-5 for orders 13 and 14. Against exact rational arithmetic Origin's own coefficients are off by up
  to 1.2e-5 there, and Argos's by 2.1e-5 in a coefficient that is near zero by cancellation (1e-10 absolute).

## API

```rust
let rep = fit_linear(&x, &y, &LinearOptions::default())?;           // Intercept, Slope
let rep = fit_polynomial(&x, &y, 3, &PolyOptions::default())?;      // Intercept, B1, B2, B3
let (rep, curve) = fit_polynomial_with_curve(&x, &y, 3, &PolyOptions::default())?; // curve.eval(x)
```

- `LinearOptions { fix_intercept, fix_slope, weighting, confidence_level (0.95),
  scale_errors_by_reduced_chi_sqr (true) }`. `PolyOptions` has the same without `fix_slope`.
- `Weighting::Instrumental(errors)` carries the y-error column (one value per input row);
  there is no separate argument. `Weighting::Direct(weights)` likewise.
- Both fixed parameters of a line is an error (nothing to fit).
- The report's `status` is `Exact`, `iterations` is `None`, `pearson_r` is set for orders 1 only.

## Our own rules for odd inputs (Origin not run on these)

- A confidence level that is not strictly between 0 and 1 is refused with an error.
- When y does not vary (the total sum of squares is zero or only rounding noise), R-square,
  adjusted R-square and Pearson's r are NaN and a warning is added. Origin 2016 agrees for `fitlr` (r missing) and
  the nonlinear Line fit (R-square and adjusted R-square missing, chi-square and residual sum 0); `fitpoly` reports
  r as 0 for the same data (measured T716, y = 5 at x 1..6, `re-workspace/scratch/t716`). Argos keeps NaN for the
  polynomial too.
- The confidence limits are value plus or minus the Student t critical value times the standard
  error, and the ANOVA F equals the squared t of a straight line's slope: these are checked against
  our own formulas only, not against an Origin dialog report.

## What was not checked against Origin

- The Linear Fit and Polynomial Fit dialogs' own report sheets (only `fitlr`, `fitpoly` and
  `nlfit` could be driven). If the dialog's ANOVA or R-square for fixed parameters differs from
  `fitlr`/`fitpoly`, only the corresponding fields would change.
- The dependency column of a linear fit (Origin's library fills it; Argos leaves it blank).

## Measured through the library functions (2026-12-23)

`tools/origin-ref/cases/linfit_lib.json` (143 cases, helper `numbers-ref.c`): `ocmath_linear_fit` and
`ocmath_polynomial_fit` with no, direct and instrumental weighting, scaled and unscaled errors, levels 50 to
99.9 %, fixed intercept and fixed slope, missing values, three and two points, X near 1e5, orders 1 to 5 and 9
to 14. Values, errors, t, p, the statistics (the adjusted R-square with a fixed slope included) and the ANOVA
table agree, except where a bullet here says otherwise. Of the 143, 87 are the first round; 56 came later, fits
whose held value does worse than the total, or exactly as well: 28 `worse_*` (four more through `fitlr` and
`fitpoly` in `fitlin.json`), 16 `level*` and 12 `offset_*`. Rules these added:

- **A fit worse than the total** (RSS above the total sum of squares, which needs a held intercept or slope):
  R-square (COD), r, the model sum of squares, F and Prob>F are blank. The straight line keeps its negative
  adjusted R-square and, with a held intercept, its negative model mean square. The polynomial (order 1 as well)
  leaves the adjusted R-square and the model mean square blank too. A difference of rounding size does not count:
  RSS equal to the total gives R-square 0, model SS 0, r 0 and adjusted R-square as for RSS = total (with a held
  parameter; a negative difference of rounding size also without). "Rounding size" is `4 eps (n total + sqrt(total *
  sum w y^2))`: it grows with the size of y. Cases `level00` to `level15` (a slope held at 0, y values about 0 and about
  1e4, 5 to 20 points, no and instrumental weights) and `offset_*` (a slope held at twice the fitted one, y offset by
  100 to 1e5). Origin is not consistent on the second kind: of 481 such lines (offsets 0 to 1e7) it gave 0 on 246,
  blanks on 122 and a tiny number on 113, by its own rounding; Argos gives 0 on all of them (case `offset_noise`).
  A held slope that misses the level point by less than the rounding size is taken as level too (1 part in 1e9 with y
  near 1e6: 22 of 80 lines, where Origin gives a value or blanks). Just above that size Argos's model SS, a difference
  total - RSS, has few digits (case `offset_near2`: 2.6e-4 relative from exact arithmetic, Origin 3e-8). Multiple
  linear regression clamps a negative rounding difference in the same way (not measured there).
- **y on a large offset** (slope held at 0, y = offset + noise of size 1): Origin loses digits, Argos agrees with exact
  arithmetic and keeps its own numbers. Origin's residual SS is off by 2e-8 to 4e-8 relative at offset 1e4, 5e-5 to
  5e-4 at 1e6, 0.6 to 7 % at 1e7, and at 1e8 is 0, 32 or -32 for true values of 3.4, 8.1 and 25.9 (5, 8 and 20 points;
  cases `offset_digits7`, `offset_digits8`).
- With a constant y (total 0) and a held slope that does not fit it, Origin gives an adjusted R-square of
  -infinity; Argos leaves it blank. With a held slope that fits it exactly, Argos's residual of rounding size gives
  a tiny intercept error and a huge t where Origin leaves t and Prob>|t| blank (both known differences).

- Without degrees of freedom (two points, two parameters) there are no errors, t or p, with weights and unscaled
  errors too; the model row keeps its sum of squares and mean square, F and Prob>F stay blank.
- The library's R has no sign (`fitlr`'s has the sign of the slope).
- With a fixed slope the library still returns F = model SS / error MS although the model has no degrees of
  freedom; Argos leaves F and Prob>F blank (kept as a known difference).
- The library leaves the error of a fixed parameter missing; Origin's report sheets and Argos show 0.
- Fixed parameters inside `nlfit` (the tree key that fixes a parameter was not found), so the
  fixed-parameter definitions rest on `fitlr` and `fitpoly` only.
