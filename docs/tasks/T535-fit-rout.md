# T535: Robust fit and outlier removal (ROUT)

**Status:** done 2026-11-30 (Claude Windows "claude:gmail", fitting "Robust fit and outlier removal"). The gaps row
"Assay analysis and dose-response extensions" (Origin 2027) left robust-regression outliers: nonlinear fits can run
ROUT (Motulsky and Brown 2006): a Cauchy-weighted robust fit, a false-discovery-rate outlier test at Q and the
least-squares fit without the outliers, from the NLFit window, `sheaf fit --rout Q` and MCP. Not measured in Origin.
**Size:** S. **Spec:** fitting.md, "Robust fit and outlier removal".

## Left

- Marking the outliers on the graph and in the sheet (masking them); the robust fit's own report; weighted fits.

## Tests

- `crates/fit/tests/rout_reference.rs`: three cases against numpy and scipy (`tools/rout-ref.py`).
- `crates/fit/src/rout.rs`: RSDR, a planted outlier, clean data, a bad Q.
- `crates/core/src/fitting.rs`: `rout_leaves_planted_outliers_out_of_a_nonlinear_fit`.
- `crates/cli/tests/fit.rs`: `rout_leaves_an_outlier_out_of_the_fit`.
