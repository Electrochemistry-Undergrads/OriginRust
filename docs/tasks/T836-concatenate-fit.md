# T836: Multi-Data Fit Mode "Concatenate Fit" in Fit Linear, Polynomial Fit and NLFit

**Status:** done 2026-12-27, not measured (the joined fit follows OriginLab's help; the report layout is not measured).
Size: M

## Goal
Several Y columns of one sheet are joined into one data set and fitted once: one set of parameters, one curve.
Works for every curve model (linear, linear with X error, polynomial, nonlinear, formula, FDF) in the fit window,
on the command line and in MCP. Spec: `docs/spec/fitting.md` section 10. Parity row "Fit range and several Y columns".

## Origin facts (all from OriginLab's published help; nothing here was measured in Origin)
- Multi-Data Fit Mode offers "Independent - Consolidated Report", "Independent - Separate Report", "Concatenate"
  (NLFit calls it "Concatenate Fit"): "All input datasets are concatenated and fitted as one curve."
  Source: docs.originlab.com/origin-help/lr-dialog/ and .../origin-help/pr-dialog/.
- NLFit also: "replicate data will not be combined before fitting but treated as individual data points."
  Source: .../origin-help/nlfit-dialog-settingstab/.
- Fit Linear, Fit Linear with X Error, Polynomial Fit and NLFit all have it; Global Fit is NLFit only; Quick Fit has
  none. Source: table on .../quick-help/multi-dataset-fitting/. The control shows only with more than one data set.
- Plot types "Raw Data / Mean,SD / Mean,SE" for the source graph exist in this mode (not built here, see Left out).

## Argos's choices (the help does not say; write them so in the spec)
- One fit of the stacked points (dataset 1 rows, then dataset 2 rows, ...). Degrees of freedom = used points - free
  parameters. The statistics are exactly those of one data set holding all points (corrected total about the mean of
  ALL points, n - 1 degrees of freedom). This differs from a global fit, whose corrected total is per data set.
- Each Y uses its own X column. All Y columns must be in one sheet. The rows setting applies to each column alone.
  Weights: each column's own Y-error column (instrumental), or the one chosen column (direct).
- Results: one `Fit..<k>` parameter sheet, one `..Stats` sheet, one `FitCurve` sheet, spanning the X range of all
  points. Every Y column gets its own "Fitted <name>" and "Residual of <name>" columns after it.
- Stats sheet: Data = the column labels joined with "; ", Rows = "all rows of each column" (or "a to b of each
  column"), extra row "Multiple datasets" / "Concatenate Fit". Curve column name: "Fit of B, C".
- Refused with a message: ROUT; surface fit; residual columns, outliers and residual plots (they need splitting by
  column). Allowed: R value, Root-MSE, norm, Lack of Fit test (useful here: replicate columns), bands, Find X/Y,
  EC50 marks, orthogonal distance regression.
- One column only: behaves exactly as `Project::fit`.

## Where
- `crates/core/src/fitting.rs`: `Project::fit_with` (about line 545), `fit` (957), `collect_fit_data`, `fit_multi`
  (1081), `plot_fit` (just after it), `run_engine`, `stats_rows`. `resolve_rows` is in `crates/core/src/analysis.rs`.
- `crates/core/src/fitting/residuals.rs`: `ResidualOptions` (`columns`, `outliers`, `plots`), `prepare`, `add_rows`.
- `crates/app/src/dialogs/fit.rs`: `enum MultiMode` (166), `trial` (595), `session_key` (684), `refresh_preview`
  (1594), `iterative_or_global`/`multi`/`global`/`requests` (917-945), "Multiple datasets" radios (1292), the Fit and
  Done block (about 1870), `residuals_allowed`, test hook `also_fit_for_test`.
- `crates/app/src/dialogs/fit_residuals.rs`: `enum Allowed`, `ResidualControls::options` and the tick boxes.
- `crates/ops/src/args.rs` (near `global`, about 282), `crates/ops/src/cli_fit.rs` (30), `crates/ops/src/fit.rs`
  (`FitSpec` ~75-145, `run` ~388-495, `run_surface` unsupported list, `fit_graph` ~599), `crates/cli/src/fit.rs`
  (~176-205), `crates/mcp/src/schemas.rs` (~823), `crates/mcp/src/tools.rs` (~1152, `FitArgs` ~1760, `fit_spec`
  ~1850, `FitRun::Fits` ~1975).

## Steps
1. core: split `fit_with` into two private parts without changing behaviour. (a) "gather": everything under
   "gather the input" for one request, returning a struct {id, sheet_index, first, last, n_rows, source_label,
   source_name, y_units, x_name, x_units, x_error_label, FitData}. (b) "place": everything from `engine(&data)` on,
   taking a slice of those parts plus the joined FitData. `fit_with` = gather once + place. Run the existing tests.
2. core: `pub fn fit_concatenated(&mut self, requests: &[FitRequest]) -> Result<FitOutcome, FitRequestError>`.
   Check: not empty, no surface, same sheet, no repeated y, no ROUT and no residual columns/outliers/plots when
   there is more than one request. Gather each; append x, y, y_error, x_error in order; other FitData fields from
   requests[0]; engine = `run_engine(&requests[0].model, &requests[0].params, data)` (copy what `fit` does).
3. In "place" with several parts: cut `report.fitted` and `report.residuals` into each part's length, pad each to
   that column's rows from `first`, and insert the two columns after that Y (look the position up by id each time,
   earlier inserts move columns). `FitOutcome::fitted_column`/`residual_column` = those of the first part.
   Graphs: add the curve (and bands) once to every layer that plots ANY of the Y columns; `follows` = the first Y of
   the list plotted there. Message: "Concatenate fit <model> to N columns (...)".
4. core: `plot_fit_columns(outcome, sources: &[ColumnId])`: scatter of all the columns plus the curve; `plot_fit`
   calls it with one. Use it when no graph shows any of them.
5. Window: `MultiMode::Concatenate`, radio "Concatenate Fit" between Independent and Global, enabled for every
   model, hover "One fit of all the columns joined together." `multi()` must be true for it with linear models.
   `requests()` returns no `shared` and leaves out an extra column equal to the chosen one.
   `trial`, the Fit/Done block (use the single-fit result `FitDialogOutcome::Done`, keep the EC50 mark) and
   `refresh_preview` (all columns' points and residuals, the concatenated curve) call `fit_concatenated`.
   `session_key` and the preview key MUST differ between Independent and Concatenate (both have `shared == None`):
   add the mode and all data stamps. Add `also_concatenate_for_test`.
6. Window: new `Allowed::SummaryOnly` for concatenate: R value, Root-MSE, norm and Lack of Fit on; columns, outliers
   and plots cleared and greyed, hover "Not available for a concatenated fit."
7. CLI: `--concatenate` ("Join all the --y columns into one data set and fit it once"), `conflicts_with = "global"`.
   In `ops::fit::run` refuse it (bail) with --global, --regress, --compare, --rank, --z, because MCP can bypass clap.
   `FitRun::Fits`: one outcome; add a way to pass all columns to `fit_graph` (`--plot` and MCP `plot` show all).
8. MCP: property `concatenate` (boolean) beside `global` in the schema, `FitArgs`, `fit_spec` and the options bridge.
9. Docs: a paragraph in `fitting.md` section 10 (from the two sections above, "not measured"), remove "Concatenate
   Fit" from the parity row (it stays partly done: no consolidated report), task row and brief status.

## Tests and reference numbers
Computed with statsmodels 0.x / scipy in `/opt/ref/bin/python` (independent of Argos). Compare to 1e-8 relative
(example 3: 1e-6).

Example 1, Linear. x = 1,2,3,4,5 (shared). y1 = 2.1,3.9,6.2,7.8,10.1; y2 = 2.4,4.3,5.9,8.4,9.8.
- Intercept 0.27, SE 0.1693184869, t 1.594627999, p 0.1494615976, 95 % -0.1204491309 .. 0.6604491309
- Slope 1.94, SE 0.05105144464, t 38.00088349, p 2.524820756e-10, 95 % 1.822275158 .. 2.057724842
- n 10, dof 8, RSS 0.417, reduced chi-square 0.052125, R2 0.9944906129, adj 0.9938019395
- ANOVA model SS 75.272, corrected total SS 75.689, F 1444.067146, Prob>F 2.524820756e-10
- Lack of fit: DF 3, SS 0.022; pure error DF 5, SS 0.395; F 0.09282700422, Prob>F 0.9607908614
- Residuals of y1: -0.11,-0.25,0.11,-0.23,0.13; of y2: 0.19,0.15,-0.19,0.37,-0.17
- (The separate fits give 0.05/1.99 and 0.49/1.89: a test that only matches these is wrong.)

Example 2, Polynomial order 2, instrumental weights, sheet X Y Yerr X Y Yerr with different lengths.
A: x = 0,1,2,3,4,5; y = 1.2,2.8,7.1,12.9,21.2,30.8; err = .2,.3,.4,.5,.6,.8
B: x = 0.5,1.5,2.5,3.5,4.5; y = 1.9,4.4,9.6,17.1,25.7; err = .3,.3,.5,.7,.9
- Intercept 1.17334509 (SE 0.09561193132), B1 0.7157881776 (0.1290784302), B2 1.059755045 (0.03117121779)
- n 11, dof 8, weighted RSS 2.250616336, reduced chi-square 0.281327042, R2 0.9993506826, adj 0.9991883532
- F 6156.315273, Prob>F 1.777576127e-13; fitted A row 2 = 2.948888313, fitted B row 1 = 1.79617794

Example 3, ExpDec1 (y = y0 + A1 exp(-x/t1)), no weights.
A: x = 0..9; y = 12.1,8.3,5.9,4.4,3.2,2.7,2.0,1.8,1.5,1.45
B: x = 0.5,1.5,2.5,3.5,4.5,6.5,8.5; y = 10.2,6.8,5.2,3.6,3.1,2.1,1.6
- y0 1.256793623 (SE 0.08364219978), A1 10.84934921 (0.1134972569), t1 2.375781773 (0.0652444164)
- n 17, dof 14, RSS 0.2539320929, reduced chi-square 0.01813800664, R2 0.9984715289, adj 0.9982531759
- Dependency 0.8474930124, 0.5141648466, 0.8139525044

Other tests
- core: one-column `fit_concatenated` equals `fit`; X range rows applied per column; columns of two sheets, ROUT and
  residual plots refused with nothing changed; a graph of both columns gets exactly one curve; one undo removes all.
- app (copy `the_fit_window_fits_several_columns_independently_or_as_a_global_fit` in `ui_tests.rs`, but put the new
  test in a file under `app/ui_tests/`): radio present; Fit with Linear makes `FitLinear1` only, no `FitLinear2`.
- cli (`crates/cli/tests/it/fit.rs`): example 1 with `--concatenate`; `--concatenate --global` is an error.
- mcp: `concatenate: true` gives one outcome.

## Done when
The three examples pass, a picture of the window with the three radios and of a graph with two data sets and one curve
has been looked at, `python3 tools/check.py push` then `wait` end with `ok merged`.

## Don't
- Do not change the numbers or sheets of Independent or Global fits. Do not loosen existing tests.
- Do not average replicates. Do not call anything here measured in Origin.

## Not measured (to check in Origin later)
The report layout, the names in "Input Data", where fitted and residual columns go, the order of the joined points,
whether residual plots split by data set.

## Left out
- Independent - Consolidated Report: a different report layout, its own task.
- Plot types Raw Data / Mean,SD / Mean,SE: needs data from a graph and a new plot kind of the means.
- Residual columns, outlier list and residual plots for concatenated data: the rows must be mapped back per column.
- ROUT: its left-out rows would have to be reported per column.
- Columns from several sheets or books: the window offers only one sheet's columns.
