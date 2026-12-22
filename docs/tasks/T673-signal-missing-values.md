# T673: Missing values inside signals for Decimation, Convolution, Correlation, Hilbert and Deconvolution

**Status:** done 2026-12-08 (Claude Windows "claude:gmail", `docs/spec/analysis-tools.md` 13 and 13.4). Measured in
Origin 2016 (`re-workspace/scratch/t673`, local only).
**Size:** S.

## What it does

Argos refused a missing value inside a signal for every signal processing tool, a choice made while Origin's handling
was not measured (the earlier probes could not make a missing cell from LabTalk; `cell(r,c) = NANUM` does).
Origin 2016:

- `decimate` leaves out each row whose X or Y is missing, decimates and filters the others, and puts a missing row
  back at each left-out row's own index (rows of 0 reach an index past the end): `argos_calc::decimate_skipping_missing`.
- `conv`, `deconv` and `hilbert` read a missing value in the signal or response as 0 (`cohere` already did).
- `corr1` leaves missing values out of both signals.
- `fft1` refuses them, as Argos already did.

## Left

- A missing value set in a column's last cell counts in Origin (0 for `conv`, a missing row for `decimate`); Argos
  drops trailing missing values as the padding of a shorter column.
- STFT, IFFT, the FFT filters and the wavelet tools still refuse missing values; not measured.

## Tests

- `crates/calc/src/decimate.rs` (`missing_rows_are_left_out_and_put_back_as_origin_2016_does`, Origin's numbers),
  `crates/core/src/analysis.rs` (`missing_values_in_signals_are_taken_as_origin_2016_does`,
  `decimation_leaves_out_a_missing_x_and_puts_it_back_as_origin_2016_does`).
