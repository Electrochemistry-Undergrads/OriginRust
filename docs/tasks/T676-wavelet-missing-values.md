# T676: Missing values in the wavelet tools and STFT

**Status:** done 2026-12-08 (Claude Windows "claude:gmail", `docs/spec/analysis-tools.md` 13 and 19.7a). Measured in
Origin 2016 (`re-workspace/scratch/t676` and `t678`, local only). Follows T673 and T674.
**Size:** S.

## What it does

- Wavelet Decompose (`dwt`) and Reconstruct (`idwt`) read a missing value as 0.
- Wavelet Denoise (`wtdenoise`) and Smooth (`wtsmooth`) leave the missing rows out and keep them missing in the
  result (X and Y).
- STFT refuses missing values, as Sheaf already did.

Sheaf refused missing values in all four wavelet tools.

## Left

- Continuous Wavelet (`cwt`) with missing values (its result is a matrix; not measured); Sheaf refuses them.

## Tests

- `crates/core/src/analysis/wavelet.rs` (`missing_values_are_taken_as_origin_2016_does`, Origin's numbers).
