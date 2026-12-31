# T803: Wavelets: pseudo-frequency, Multi-Scale DWT, 2D Decompose and Reconstruction

**Status:** done 2026-12-27: Continuous Wavelet's Use Pseudo-Frequency and Coefficient
Matrix (window, undo, heat map with the pseudo-frequencies or scales as Y labels; command line and MCP `--pseudo-frequency`, `--coefficient-matrix`, 2026-12-31); Multi-Scale DWT (window, menu, CLI); 2D Decompose and 2D Reconstruction (matrix window menu, undo,
`argos matrix wavelet2d`). Left: see the end of this brief.
**Size:** M. **Spec:** `docs/spec/analysis-tools.md` 19.9 (new), 19.8 (updated).

## Goal

Origin's Wavelet items that the 2016 measurements left open: the pseudo-frequency of Continuous Wavelet, its coefficient matrix and
image plot, Multi-Scale DWT (`mdwt`), and 2D Decompose and Reconstruction (`dwt2`, `idwt2`).

## Origin facts

- OriginLab's CWT algorithm page: `Fa = Fc / (s Delta)`, with `Fc` "derived from maximizing the FFT of the wavelet modulus". Its picture
  prints `fc=0.8125` for the Morlet wave number 5 on -8 to 8.
- The quick-help FAQ 698: the pseudo-frequency column goes to the source sheet, and the image plot takes it as its Y scale.
- Multi-Scale DWT: "a series of 1D wavelet decomposition" (`nag_dwt`); its sample report lists CA3, CD3, CD2, CD1 (the `mdwt` help).
- 2D Wavelet Decomposition: separable 1D filtering, periodic extension always; four matrices ca, ch, cv, cd.
- No measured Origin results exist for these tools (the committed case files cover `cwt` and `dwt`/`idwt`/`wtdenoise`/`wtsmooth`
  only, and they still pass).

## How it was checked

- UI: `continuous_wavelet_apply_then_ok_makes_one_pseudo_column_one_matrix_and_one_graph` (Apply then OK: one pseudo column, one matrix,
  one graph, one undo step); `matrix_wavelet2d.rs` clicks Analysis > Signal Processing > Wavelet > 2D Decompose... and 2D Reconstruction...,
  then checks the sheets, that the new book is active, the reconstruction equals the input, and two undo steps.
  `ui_tests.rs` `continuous_wavelet_pseudo_frequency_and_coefficient_matrix_write_their_outputs` clicks the two check boxes.
- CLI: `matrix.rs` `wavelet2d_decomposes_into_four_sheets_and_reconstructs_the_matrix` (4 x 6 matrix of 10(r+1)+(c+1); the
  approximation by hand: (11+12+21+22)/2 = 33 and (35+36+45+46)/2 = 81; no diagonal detail for a plane) and
  `wavelet2d_refuses_an_odd_size_and_an_unknown_wavelet`.
- `cwt.rs` `centre_frequencies_are_the_pywt_values_and_the_morlet_peaks`: pywt's centre frequencies (Morlet 0.8125 and 0.9375,
  Mexican hat 0.25, DGauss 1 to 8) and Morlet peaks within 1/32 of m/2pi; numpy reproduces the fine-grid DFT rule
  (1024 points over the support).
- `crates/core/src/analysis/wavelet.rs` `pseudo_frequency_and_the_matrix_rows_are_placed_as_origin_places_them`: uneven scales
  1, 2, 4, 8, 16 give pseudo-frequencies Fc/(s dt); the matrix row of scale 4 holds that column of the results.
- The same file, `the_rows_stand_at_the_scales_or_at_their_numbers_with_the_labels_of_a_column`: the Y range of the matrix and the
  label column of the heat map for even, falling, uneven, equal and single scales, with and without pseudo-frequency.
  `crates/plot/tests/it/cwt_heat_map.rs` reads the SVG: each label stands beside the row of its scale.
- The same file, `an_even_x_is_the_range_and_a_missing_x_at_an_end_is_filled_in_by_the_step`: blank X at either end or inside,
  falling X, jitter, no step, X near the largest number; `an_uneven_x_makes_the_matrix_count_the_rows_and_the_report_says_so`:
  logarithmic X, a sweep and unsorted rows, and their pseudo-frequency. `crates/io/tests/it/cwt_outputs.rs` saves and opens the project for these and for coefficients that overflow or are all 0;
  `matrix_wavelet.rs` `a_range_that_is_not_finite_becomes_the_column_and_row_numbers` checks the 2D quarters and back.
- UI: `auto_apply_is_not_offered_while_continuous_wavelet_makes_an_output` (the box is grey and an option change runs nothing).
- Other core tests in `analysis/wavelet.rs`: `the_matrix_follows_the_rows_of_the_run_trailing_blanks_and_masked_cells`,
  `each_signal_keeps_its_own_x_and_one_pseudo_column_needs_one_step`.
- `matrix_wavelet.rs` `the_x_and_y_range_goes_to_the_quarters_and_back` (range X 10..24, Y 100..150).
- `wavelet2d.rs` `the_quarters_are_named_as_pywavelets_and_the_diagram_name_them` (pywt quarters for Haar; the diagram's ch and cv)
  and `reconstruction_refuses_quarters_of_other_sizes_and_missing_values`.
- `wavelet.rs` `multi_scale_levels_are_limited_as_the_lengths_allow`.
- `wavelet_2d_pywt.rs`: the 2D quarters for Haar, DB2 and Bior2.2 on a 4 x 6 matrix against a numpy implementation of the rule
  (PyWavelets' filters, index `2k+1-j`). Haar also equals `pywt.dwt2(mode="periodization")` exactly, orientation and sign included.
  For DB2 and Bior2.2 `pywt.dwt2` is shifted by one sample (its even-length alignment differs), so it is not the reference there.
- The inverse of `dwt2` returns the matrix for all 21 wavelets (`wavelet2d.rs` and `wavelet_2d_pywt.rs`).
- Zero-padded levels of DB2 against `pywt.wavedec(mode="zero")` (`wavelet_2d_pywt.rs`).
- CLI `cwt_pseudo_frequency_and_coefficient_matrix_write_their_outputs` and MCP `cwt_outputs_reach_mcp_as_the_command_line_options`:
  the options make the window's outputs; the pseudo values are 0.8125 / floor(s) (Morlet 5, dt 1), the matrix rows are the results.
- CLI `wavelet_mdwt_writes_the_levels_coarsest_first`: Haar, two levels of the ramp, by hand.

## What it does now

- `argos_calc::cwt::{centre_frequency, pseudo_frequency}`: `Fa = Fc / (floor(s) * dt)`; refuses scales below 1.
- `argos_calc::wavelet2d::{dwt2, idwt2, Dwt2}`: one level of the periodic 2D transform; both sides even and at least 2; a
  missing value is refused.
- Continuous Wavelet: the heat map's Y labels are the pseudo-frequencies when that box is ticked, otherwise the scales. The X range
  of the matrix is X when that is evenly spaced, otherwise the row numbers with a note; it is always finite, so the project can always
  be opened again. The pseudo-frequency of an X that turns back is refused.
- Set Dimensions and `argos matrix` refuse an X or Y range that is not finite (tests `set_dimensions_refuses_a_range...` in the app,
  `a_matrix_range_that_is_not_finite_is_refused...` in the CLI).
- `argos analyze wavelet-mdwt FILE --y COL --wavelet W --ext periodic|pad0 --level N`; a level above the limit of the signal is refused
  with the limit (test `wavelet_mdwt_refuses_a_level_above_the_limit_of_the_signal`): the approximation `CA<N>` and the details
  `CD<N>`..`CD1` in a new sheet.

## Tried as a user

Command line, on a 4 x 6 matrix: decompose, then reconstruct into the same book; 3 x 5 (odd) refused with "needs an even length";
1 x 6 refused ("needs at least 2 points"); `--wavelet bogus` refused and listed; a constant 5 (2 x 4, db2) gives approximation 10 and
spread 0. Missing values are refused in the core tests (`matrix_wavelet2d.rs`, `wavelet2d.rs`), not typed in the app.

## Left

- No contour plot for the coefficient matrix: the heat map is the image plot.
- The 2D window's Wavelet Type is set in the window only; `argos matrix wavelet2d` takes `--wavelet`.
- MCP has no route for the 2D items (no neighbouring matrix tool has one).
- With many scales the heat map labels every 2nd, 5th, ... row (OriginLab's picture with 10 scales labels each row). OriginLab's picture
  has the first scale at the top; Argos has it at the bottom, as its other heat maps.
- Auto Apply is barred while a CWT output is ticked (use Apply); after Apply, changing an option and pressing OK adds a new set of
  outputs and does not replace the earlier ones. FFT with result graphs, Histogram and the probability plots do the same.
- Not measured against Origin: the pseudo-frequency of DGauss and Mexican hat, and of Morlet wave numbers other than 5 (same rule);
  Origin's `mdwt` missing values and length limits; the 2D window has no extension choice (Argos uses periodic, as the page says).
