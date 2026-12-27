# T15: Fitting breadth

**Status:** items 1-3 done, merged 2026-11-13; items 4-6 done, merged (`e525575`) (item 5: Rank Models compared with Origin's `funcRank` 2026-12-22: order by BIC, AIC's small-sample term only below 40 points per parameter, 100 iterations; item 6: Linear Fit with X Error compared with Origin's York routine 2026-12-23: errors scaled only when the reduced chi-square is above 1, the slope's starting value and stopping test as in Origin's York routine so that the same data give the same minimum or are refused, its confidence bands (read from the dialog's curve sheet, 2026-12-23) use the covariance scaled always; fitting.md sections 11 and 12. FV and Deming methods and correlated X-Y errors done 2026-12-26 from Origin's help, not measured (T832; fitting.md section 12). Left: `funcRank` succeeds and fails on different functions than Argos (starting values and failure tests); the NLFit window's 1 Iteration carries the damping on and a table edit restarts it, measured 2026-12-24 and matched (in Argos a change of the fitted data restarts it too; Origin's window under a data change is not measured), fitting.md section 3; Origin's three multiple-variable functions are not in Argos, section 5); item 7 (surface fits): the XYZ column part is done on branch `surface-fit` (engine, 22 functions, NLFit window, Analysis > Fitting > Nonlinear Surface Fit..., `argos fit --z`; fitting.md sections 14 and 15), matrix input left (needs the matrix work). The NLFit window has Origin's tabs, lower panel and Fit/Done/Cancel since `nlfit-origin` (merged 2026-11-13; fitting.md section 9). **Size:** L. **Branch:** `fit-breadth`. **Model:** Sonnet.
**Detail:** audit D "Missing", "Partial". **Spec:** `docs/spec/fitting.md`, `fit-function-catalog.md`,
`fdf-format.md`, `fitting-linear.md`.

## Today

- Engine `crates/fit/src/nlsf.rs` (Levenberg-Marquardt, stepping `Fitter`), library
  `crates/fit/src/library.rs` (206 one-variable functions; Origin 237 incl. 22 surface and 3
  multi-variable), FDF import `crates/fit/src/fdf.rs` (rejects several dependent variables; reaches
  188 of 237 files).
- Weighting: `FitWeighting` in `crates/core/src/fitting.rs` is None/Instrumental/Statistical; the
  engine already supports direct weights (`crates/fit/src/report.rs`). `scale_errors` (default true)
  and the linear fit's `scale_errors_by_reduced_chi_sqr` have no switch in the UI.

## Items, in order

1. Expose Direct weighting and the "scale errors with sqrt(reduced chi-sqr)" switch in the NLFit
   and Linear Fit dialogs.
2. Multi-dataset fit: independent and global (shared parameters) over several Y columns.
3. Quick fits from greyed menu items: Exponential, Sigmoidal, Single Peak Fit (they are NLFit with
   a preset function and default settings: measure Origin's defaults).
4. Simplex algorithm (algorithm combo today shows only Levenberg Marquardt).
5. Compare Models / Rank Models (AIC, BIC, F-test as in Origin's report).
6. Multiple Linear Regression; Linear Fit with X Error.
7. Surface fits and functions of 2-3 variables. Done for surface fits on XYZ worksheet columns (`surface-fit`); left: surface fits on matrices (needs `originrust-3a`'s matrix work), the three multi-variable functions, Simulate Surface.

## Origin facts already measured

Fit curve has 1000 points; live iteration limit 400; 21 fits match Origin's NLFit to 5e-10 with the
same iteration counts; fixed-parameter standard error: Origin's sheet stores 0 (branch `sheet-menus`
changes Argos's report to 0). Origin's bound handling can stop above the true constrained minimum;
Argos copies that on purpose. The NLFit window's 1 Iteration carries the damping (lambda) on, and a
change to the table restarts it (measured 2026-12-24, fitting.md section 3). Use `tools/origin-ref/nlfit-make-fixture.py` and
`nlfit-suite*.lines.txt` for new references.

## Done when

Each item matches Origin on a fixture and is reachable from the menu; checks pass.
