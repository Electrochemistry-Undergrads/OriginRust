# T674: Missing values in FFT Filters and IFFT

**Status:** done 2026-12-08 (Claude Windows "claude:gmail", `docs/spec/analysis-tools.md` 13 and 15.2). Measured in
Origin 2016 (`re-workspace/scratch/t674`, local only). Follows T673.
**Size:** S.

## What it does

- FFT Filters (`fft_filters`): a row whose X or Y is missing is left out, the other rows are filtered with the
  interval of their own X values, and the row stays missing in the result. Sheaf refused missing values.
- IFFT (`ifft1`) refuses a missing real or imaginary part, as Sheaf already did.

## Left

- Nothing: STFT refuses missing values as Origin 2016 does (measured 2026-12-08, `re-workspace/scratch/t676`).

## Tests

- `crates/core/src/analysis.rs` (`an_fft_filter_leaves_out_rows_with_a_missing_value_as_origin_2016_does`, Origin's
  numbers for a missing Y and a missing X).
