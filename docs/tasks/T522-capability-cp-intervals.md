# T522: Confidence intervals of Cp, Cpk and Cpm

**Status:** done 2026-11-29 (Claude Windows "claude:gmail", statistics 36). T425's "Left" (Origin 2027 Quality apps):
Statistics > Process Capability... and `sheaf analyze capability --confidence P` give the intervals of the within
indices Cp (chi-square) and Cpk (Bissell) with the degrees of freedom of the within sigma (subgroup ranges: Patnaik's
`k d2^2 / (2 d3^2)`; moving ranges: from the correlation of neighbouring ranges), and of Cpm with a target (Boyles).
Not measured in Origin.
**Size:** S. **Spec:** statistics 36.

## Left

- One-sided bounds; a pooled-deviation within estimate (and its `sum (n_i - 1)` degrees of freedom).

## Tests

- `crates/calc/tests/capability_cp_ci_reference.rs`: six cases against numpy/scipy (`tools/capability-cp-ci-ref.py`,
  which also checks d2, d3, the range correlation and the degrees of freedom by integration and simulation).
- `crates/core/src/analysis/capability.rs`: the Box-Cox case's intervals hold Cp, Cpk and Cpm.
- `crates/cli/tests/analyze.rs` and `crates/app/src/app/ui_tests.rs`: the new columns.
