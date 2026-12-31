# T535: Robust fit and outlier removal (ROUT)

**Status:** done 2026-11-30 (Claude Windows "claude:gmail", fitting "Robust fit and outlier removal"). The gaps row
"Assay analysis and dose-response extensions" (Origin 2027) left robust-regression outliers: nonlinear fits can run
ROUT (Motulsky and Brown 2006): a Cauchy-weighted robust fit, a false-discovery-rate outlier test at Q and the
least-squares fit without the outliers, from the NLFit window, `argos fit --rout Q` and MCP. Not measured in Origin.
**Size:** S. Masking the outliers (Left, below) was added later. **Spec:** fitting.md, "Robust fit and outlier removal".

## Left

- The robust fit's own report; weighted fits.

Done since: "Mask the outliers" (under ROUT) masks the outlier cells of the Y column after the fit, in the same undo step; see
`fitting.md`, "Robust fit and outlier removal", item 5.

## Tests

- `crates/fit/tests/rout_reference.rs`: three cases against numpy and scipy (`tools/rout-ref.py`).
- `crates/fit/src/rout.rs`: RSDR, a planted outlier, clean data, a bad Q.
- `crates/core/src/fitting.rs`: `rout_leaves_planted_outliers_out_of_a_nonlinear_fit`.
- `crates/cli/tests/fit.rs`: `rout_leaves_an_outlier_out_of_the_fit` (with `--mask-outliers --save` and the refusal without `--rout`).
- `crates/core/src/fitting.rs`: `rout_masks_the_outliers_it_leaves_out`.
- `crates/app/src/app/ui_tests.rs`: `the_fit_window_masks_the_rout_outliers_and_one_undo_takes_them_back`.
