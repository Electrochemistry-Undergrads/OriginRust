# T719: PCA on a column without spread and with fewer rows than columns, measured in Origin 2016

**Status:** done 2026-12-13 (Claude Windows "claude:gmail", `docs/spec/statistics.md` section 17). Measured with `pca`
(`re-workspace/scratch/pca-edges`, local only). From the spec survey of 2026-12-11.
**Size:** XS.

## What it does

- A column without spread no longer stops the analysis: its variance is 0, its correlations (its own included) are 0,
  so its loadings and its eigenvalue are 0 (Argos refused it).
- A correlation analysis gives each component's share of the number of variables, so with such a column the total
  stays below 100 % as in Origin.
- Fewer rows than columns was already accepted; Origin's eigenvalues and loadings are now in a test.

## Tests

- `crates/calc/src/pca.rs` (`a_column_without_spread_and_fewer_rows_than_columns_as_origin`).
