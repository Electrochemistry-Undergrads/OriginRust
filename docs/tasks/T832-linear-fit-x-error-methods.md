# T832: Fit Linear with X Error: FV and Deming methods, correlation of the X and Y errors

**Status:** done 2026-12-26, not measured: FV, Deming and the correlation r != 0 follow OriginLab's help; York with r = 0 is the measured one (fitting.md section 12). Engine, core, CLI, MCP, window; see docs/spec/fitting.md section 12. Claimed 2026-12-26 (cloud session, `claude/sleepy-brown-d0b0im`).
**Size:** M. Left of T15 item 6. No other session's task covers it.

## Goal
Analysis > Fitting > Linear Fit with X Error gets Origin's Computation Method (York, FV, Deming), the York option
Correlation Between X and Y Errors, and Deming's Standard Deviation of X and of Y. Also in `argos fit` and MCP `fit`.
The York result with correlation 0 must not change by one bit.

## Origin facts
Sources: [A] https://docs.originlab.com/origin-help/ref-linear-xerr/ (Algorithms), [D]
https://docs.originlab.com/origin-help/linearfit-xerr-dialog/ (dialog). Both are help pages: NOTHING about FV,
Deming or a non-zero correlation was measured in Origin. York with correlation 0 is measured (fitting.md section 12).

- [D] Fit Control > Computation Method: York, FV, Deming.
- [D] "Correlation Between X and Y Errors": York only; "value range from 0 to 1"; 0 if the errors are unrelated.
- [D] "Standard Deviation of X" and "Standard Deviation of Y": Deming only; only their ratio matters.
- [D] Output of FV: parameter Value and Standard Error only. LCL, UCL, t, Prob>|t|, CI half width and all Fit
  Statistics are "for York and Deming method only".
- [A] York with correlation r_i, `sx, sy` the errors, `b` the slope:
  `W_i = 1/(sy^2 + b^2 sx^2 - 2 b r sx sy)`; `Xbar = sum W X / sum W`, `Ybar` alike; `U = X - Xbar`, `V = Y - Ybar`;
  `b_i = W_i [U sy^2 + b V sx^2 - (b U + V) r sx sy]`; `b = sum W b_i V / sum W b_i U` (iterate);
  `a = Ybar - b Xbar`; `x_i = Xbar + b_i`, `xbar = sum W x / sum W`, `u = x - xbar`;
  `var b = 1/sum W u^2`, `var a = 1/sum W + xbar^2 var b`; `S = sum W (Y - a - b X)^2`, `df = n-2`.
- [A] FV (Fasano and Vio 1988): `W_i = 1/(b^2 sx^2 + sy^2)`, weighted means as above, `b` solves
  `A b^2 + B b - C = 0` with `A = sum W^2 sx^2 U V`, `B = sum W^2 (sy^2 U^2 - sx^2 V^2)`,
  `C = sum W^2 sy^2 U V`, iterated from the unweighted slope; `a = Ybar - b Xbar`.
  Standard errors: "please refer to Linear Regression Model" (no formula).
- [A] Deming: X errors i.i.d. N(0, s^2), Y errors i.i.d. N(0, L s^2) (L = 1 is orthogonal regression).
  So `L = (SDy/SDx)^2`. The error columns are not in the formulas. With unweighted means xm, ym, `u = x - xm`,
  `v = y - ym`, `SXX = sum u^2`, `SYY = sum v^2`, `SXY = sum u v`:
  `b = (SYY - L SXX + sqrt((SYY - L SXX)^2 + 4 L SXY^2)) / (2 SXY)`, `a = ym - b xm`.
  `RSS = sum (y - a - b x)^2 / (L + b^2)` (the minimum of [A]'s formula 33 over the true X),
  `s2 = RSS/(n-2)` (Reduced Chi-Sqr), `w = 1/(s2 (L + b^2))`, `z_i = w s2 (L u_i + b v_i)`, `zb = mean z` (0),
  `Q = 1/(w sum (u v / b + 4 (z - zb)(z - u)))`, `var b = Q^2 w^2 s2 sum (L u^2 + v^2)`,
  `var a = 1/(n w) + 2 (xm + 2 zb) zb Q + (xm + 2 zb)^2 var b`, `cov(a,b) = -xm var b`.
  Checked: these agree to 12 digits with error propagation through the estimator (mpmath derivatives).
- [A] Deming report: t = value/SE, Prob = two-sided t with n-2, limits value +- t(n-2) SE; DF, RSS, Reduced
  Chi-Sqr, Pearson's r, Root-MSE = sqrt(RSS/(n-2)), covariance and correlation matrix; `R^2 = 1 - RSS/TSS`,
  `TSS = sum (y - ym)^2`.

## Argos's choices (help says nothing; write them into fitting.md as such)
- Defaults: York, correlation 0, SDx = 1, SDy = 1. SDs must be finite and above 0.
- Correlation: one number for all points, accepted for -1 < r < 1 (the help gives 0 to 1; negative ones are valid
  in York's equations). Refused if not 0 with FV or Deming.
- York with r != 0: same starting slope, stopping test (1e-15, 500 steps) and error scaling (only when the reduced
  chi-square is above 1; covariance always) as with r = 0.
- FV standard errors: weighted straight line with the final W, scaled by s2 = S/(n-2) always:
  `var b = s2 / sum W U^2`, `var a = s2 (1/sum W + Xbar^2 / sum W U^2)`, `cov = -s2 Xbar / sum W U^2`.
- FV root: the `+` root; write it as `2C/(B + sqrt(B^2+4AC))` when B >= 0, else `(-B + sqrt(B^2+4AC))/(2A)`.
  Stop when `|b'-b| <= 1e-13 (|b'|+|b|)`, at most 500 steps, else the "did not converge" error.
- FV needs X errors like York (a missing Y error column counts as 1). Its t, Prob, LCL, UCL, ANOVA, R^2,
  adj. R^2, r, RSS and reduced chi-square cells are blank (NaN / None), as Origin's page lists none.
- Deming needs no error column; rows are left out only for a missing x or y; weighting other than None is refused.
  No ANOVA table, adj. R^2 blank. Pearson's r is the plain r of x and y (as measured for York).
- FV and Deming need n >= 3. All x equal is refused; Deming with SXY = 0 is refused (slope 0 or infinite).
- Confidence bands for all three from the covariance matrix (existing code). Deming prediction bands:
  pass `L * s2` (the Y scatter) where York passes the reduced chi-square to `Bands::from_variances`.
- Stats sheet rows "Computation method", and "Correlation of X and Y errors" or "Standard deviation of X / Y".

## Where
- `crates/fit/src/xerr.rs`: add `pub enum XErrMethod { York, Fv, Deming }` and to `XErrOptions` the fields
  `method`, `correlation`, `sd_x`, `sd_y` (Default = York, 0, 1, 1). `fit_linear_xerr` and `york_slope` get the
  branches. In `york_slope` keep the present lines for r == 0 exactly (order of arithmetic matters, see its doc
  comment); add a separate branch for r != 0. FV and Deming as own functions. Update the module doc.
- `crates/core/src/fitting.rs`: `FitRequest` and `FitData` get the same settings (follow every place that builds
  `FitData`/`FitRequest`; the compiler names them, also `fitting/datasets.rs`). `gather_x_error` (~line 981): Deming
  needs no X-error column. `FitModel::LinearXError` arm (~line 1554): pass options; Deming ignores `d.x_error`.
  `stats_rows` (~line 490) or the caller (~line 762): the new rows. `FitModel` itself stays unchanged.
- `.argos`: nothing new is saved (`SavedCurve::XErrorLine` keeps intercept and slope; report sheets are sheets).
- `crates/app/src/dialogs/fit.rs`: shown only for `FitKind::LinearXError` (Settings tab, near the top of
  `advanced_ui` "Fit Control"): ComboBox "Computation Method"; DragValue "Correlation Between X and Y Errors"
  (York); "Standard Deviation of X" / "of Y" (Deming). Copy the `.x_error_col` ComboBox at ~line 1225. Fill them in
  `request()` (~line 840). Data Selection has an X errors combo only for `odr()`; leave that. With Deming set
  weighting None. No menu change (menu item exists, `menus.rs` ~2218).
- `crates/ops/src/args.rs` (~line 249) and `ops/src/fit.rs` (`FitSpec` ~line 72, checks ~line 340, request ~line
  446): `--xerr-method york|fv|deming`, `--xy-corr R`, `--sd-x V`, `--sd-y V`. Refuse them for other models, and
  --xy-corr outside York, --sd-x/--sd-y outside Deming.
- `crates/mcp/src/schemas.rs` (~line 768) and `mcp/src/tools.rs` (key list ~line 1047, `FitArgs` ~line 1775,
  `fit_spec` ~line 1833): `xerr_method`, `xy_correlation`, `sd_x`, `sd_y`. Add to `docs/spec/mcp.md` (~line 353).
- Docs: `docs/spec/fitting.md` section 12 (replace the sentence "Not in Argos: the FV and Deming methods ...";
  say "from Origin's help, not measured"), `docs/tasks/origin-comparison-open-points.md` line ~30, parity row
  "ODR, fit with X error" (line ~279), T15 status, the task row.

## Steps
1. Engine and unit tests in `xerr.rs`. 2. Core. 3. CLI and MCP. 4. Dialog. 5. Docs.

## Tests and reference numbers
Data (book `d1` of `tools/origin-ref/cases/linxerr.json`), n = 8:
x = 1..8; y = 2.3, 3.9, 6.4, 7.7, 10.6, 11.5, 14.4, 15.8;
sx = 0.1, 0.2, 0.15, 0.3, 0.25, 0.2, 0.1, 0.35; sy = 0.2, 0.3, 0.25, 0.4, 0.3, 0.2, 0.45, 0.3.
Numbers from mpmath at 50 digits (York and FV values by direct minimisation; Deming standard errors by error
propagation through the estimator). Test to relative 1e-8.

| quantity | York r=0 (unchanged) | York r=0.5 | FV |
|---|---|---|---|
| Intercept | 0.2919324903 | 0.2935273080 | 0.2919324903 |
| Slope | 1.960024452 | 1.960429865 | 1.960024452 |
| SE Intercept | 0.2860308219 | 0.2275666565 | 0.2379693217 |
| SE Slope | 0.06851414294 | 0.05736207067 | 0.05663782074 |
| S | 4.179720733 | 7.331264251 | (blank) |
| reduced chi-sqr | 0.6966201222 (not scaled) | 1.221877375 (scaled) | (blank) |
| cov aa | 0.05699302168 | 0.05178658315 | 0.05662939809 |
| cov ab | -0.01135582548 | -0.01076900086 | -0.01119529226 |
| cov bb | 0.003270065667 | 0.003290407152 | 0.003207842738 |

| Deming | SDx=1, SDy=1 | SDx=1, SDy=2 (L=4) |
|---|---|---|
| Intercept | 0.1787049516 | 0.1963409388 |
| Slope | 1.976954455 | 1.973035347 |
| SE Intercept | 0.3304400526 | 0.3299077532 |
| SE Slope | 0.06548624402 | 0.06537515333 |
| RSS | 0.2185619996 | 0.1355700858 |
| reduced chi-sqr | 0.03642699993 | 0.02259501430 |
| cov ab | -0.01929801670 | -0.01923259803 |
| R^2 | 0.9986633520 | 0.9991709012 |
| t Slope | 30.18885083 | 30.18020221 |
| 95 % limits Slope | 1.816715389, 2.137193522 | 1.813068109, 2.133002585 |
| Prob>|t| Intercept | 0.6081157582 | 0.5734956500 |
| Prob>|t| Slope | 8.764817967e-8 | 8.779812627e-8 |

Pearson's r = 0.9967278719.
More tests: FV slope equals York r=0 slope (1e-10); Deming with x and y swapped and SDs swapped gives slope 1/b;
Deming fits without any error column; the refusals above; a CLI test beside `crates/cli/tests/it/fit.rs` ~line 297;
an MCP test; a UI test beside `crates/app/src/app/ui_tests/fit_find_xy.rs` (open `FitKind::LinearXError`, choose
Deming, Fit, check the slope). Existing `linxerr` and `linfit_xerr` cases must pass untouched.

## Done when
`argos fit d1.csv --model linearx --y B --xerr C --weight instrumental --yerr D` gives the York column;
`--xy-corr 0.5`, `--xerr-method fv`, `--xerr-method deming --sd-y 2` give the other columns; the window offers the
same; `python3 tools/check.py push` passes. Attach a picture of the Fit window with Deming chosen.

## Don't
- Do not change the York path for r = 0, `START_C`, `STEP_TOL` or any test or tolerance.
- Do not write "measured" for FV, Deming or r != 0.
- Do not use ODRPACK code for these (that is T764's separate algorithm).

## Not measured / Left out
- FV, Deming, r != 0: all from help; FV's standard errors and the defaults are Argos's.
- Left out: "Invalid Weight Data Treatment" (custom weight), Multi-Data Fit Mode, result table on graphs,
  per-point correlation column: other options of the same dialog, separate from the methods.
- Left out: FV for all four x/y error combinations in Origin (needs Origin).
