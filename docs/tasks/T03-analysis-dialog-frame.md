# T03: Analysis dialogs: Recalculate, Output, smoothing methods, pkFind options

**Status:** done, merged (`859c78e`): items 1 to 4 and Auto Apply. Recalculate Auto and Manual also work for Differentiate, Normalize (both methods), Subtract Baseline, Interpolate, Simple Curve Math, Simple Column Math, FFT Filter, Envelope, Hilbert and Trace Interpolation (leftover, 2026-12-31; spec analysis-tools.md section 9); the statistics, wavelet, STFT and convolution tools still run once. Left: pkFind methods `win`, `first`, `second`, `residue` were measured but their rules are not reproduced (2026-11-14: more measurements and the hypotheses already ruled out in analysis-tools.md 7); `hwidth` at an exact grid multiple (0.2 on a 0.1 grid) differs per peak; no saved dialog themes; the Output choice is offered for the six column-writing tools only; Cancel keeps what Apply or Auto Apply already made.
**Size:** M. **Branch:** `analysis-frame`. **Model:** Sonnet.
**Detail:** audit B "Analysis X-Function dialogs", D "Partial".
**Spec:** `docs/spec/gui-look.md` around the X-Function dialog (search "Recalculate"),
`docs/spec/ui-command-map.md` (Smoothing), `docs/spec/xfunction-index.md` (smooth, pkFind),
`docs/spec/analysis-tools.md`.

## Goal

The shared analysis-tool frame and its tools behave like Origin's X-Function dialogs.

## Items

1. **Recalculate:** the combo in `crates/app/src/dialogs/analysis.rs` (search `"Recalculate"`) shows
   only None; Manual/Auto disabled; choice not stored. Origin's default is **Manual**. Store the mode on
   the result (ADR 0005 analysis results) and recalculate when the source changes (Auto) or on
   request (Manual), reusing the formula recalculation design of column formulas.
2. **Output node:** greyed text today; Origin lets you pick the output range (new columns / new
   sheet / existing columns). Implement the choices ADR 0005 already supports.
3. **Smoothing methods:** add Lowess, Loess and Binomial to `crates/calc/src/smooth.rs` and the dialog.
   Get reference numbers from Origin (`smooth` X-function, `method:=lowess|loess|binomial`) with
   `tools/origin-ref/run-labtalk.ps1`, commit as fixtures like `smooth-suite1.labtalk.txt`.
4. **Find Peaks options:** Argos uses "Neighbours compared" and keep rules; Origin's pkFind has
   smoothing points, direction, height/width thresholds, foot height, max half width and "residual
   after 1st derivative" (spec only, not run). Measure pkFind with `pkfind-suite*.labtalk.txt` as a
   template, then add the options to `crates/calc/src/peaks.rs`.

## Done when

Recalculate Manual/Auto works for at least Smoothing, Integrate and Find Peaks with UI tests; the
three smoothing methods match Origin fixtures; pkFind options match measured cases; checks pass.

## Don't

The Peak Analyzer wizard is T04, not here.

## Left of the Recalculate leftover (2026-12-31)

- A run that gives a sheet another X column, or takes one away, in the same update in which a run reading it was already done or
  was due: that run keeps its result until its input changes again. It needs a result column whose designation was changed by hand.
- Refresh and Recalculate of several waiting Manual runs, and filling a workbook template, go in the order in which the runs were
  made: a chain may need a second press.

Done (2026-12-31): a calculated column that reads the result of a linked analysis is right after one edit of the
analysis input, also through chains (input, run, formula, run, formula) and with Manual runs, in one undo step; a run
behind another run runs once per edit; a run in a circle through other runs or column formulas runs once per edit,
after the values that reach it from outside the circle are there, and does not write over a column the edit changed; a
column formula that reads the header of a run's result follows it (`crates/core/src/settle.rs`,
`crates/core/src/analysis_link.rs`, spec analysis-tools.md section 9). The values of such a circle are not Origin's
(not measured); the limit on turns is a guard, not measured.
