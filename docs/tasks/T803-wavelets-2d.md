# T803: Wavelets: pseudo-frequency, Multi-Scale DWT, 2D Decompose and Reconstruction

**Status:** built on `wip/T803-wavelets-2d` (2026-12-26), not yet merged: Continuous Wavelet's Use Pseudo-Frequency and Coefficient
Matrix (window, undo, heat map); Multi-Scale DWT (window, menu, CLI); 2D Decompose and 2D Reconstruction (matrix window menu, undo,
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

- UI: `ui_tests/matrix_wavelet2d.rs` clicks Analysis > Signal Processing > Wavelet > 2D Decompose... and 2D Reconstruction...,
  then checks the sheets, that the new book is active, the reconstruction equals the input, and two undo steps.
  `ui_tests.rs` `continuous_wavelet_pseudo_frequency_and_coefficient_matrix_write_their_outputs` clicks the two check boxes.
- CLI: `matrix.rs` `wavelet2d_decomposes_into_four_sheets_and_reconstructs_the_matrix` (4 x 6 matrix of 10(r+1)+(c+1); the
  approximation by hand: (11+12+21+22)/2 = 33 and (35+36+45+46)/2 = 81; no diagonal detail for a plane) and
  `wavelet2d_refuses_an_odd_size_and_an_unknown_wavelet`.
- `cwt.rs` (`morlet_centre_frequency_is_the_0_8125_printed_on_the_page`): the DFT bin rule gives 0.8125 for Morlet wave number 5.
  The page's wording (the modulus) gives bin 1 (1/16), so the wording is not reproduced; the number is.
- `wavelet_2d_pywt.rs`: the 2D quarters for Haar, DB2 and Bior2.2 on a 4 x 6 matrix against a numpy implementation of the rule
  (PyWavelets' filters, index `2k+1-j`). Haar also equals `pywt.dwt2(mode="periodization")` exactly, orientation and sign included.
  For DB2 and Bior2.2 `pywt.dwt2` is shifted by one sample (its even-length alignment differs), so it is not the reference there.
- The inverse of `dwt2` returns the matrix for all 21 wavelets (`wavelet2d.rs` and `wavelet_2d_pywt.rs`).
- Zero-padded levels of DB2 against `pywt.wavedec(mode="zero")` (`wavelet_2d_pywt.rs`).
- CLI `wavelet_mdwt_writes_the_levels_coarsest_first`: Haar, two levels of the ramp, by hand.

## What it does now

- `argos_calc::cwt::{centre_frequency, pseudo_frequency}`: `Fa = Fc / (floor(s) * dt)`; refuses scales below 1.
- `argos_calc::wavelet2d::{dwt2, idwt2, Dwt2}`: one level of the periodic 2D transform; both sides even and at least 2; a
  missing value is refused.
- `argos analyze wavelet-mdwt FILE --y COL --wavelet W --ext periodic|zero --level N`: the approximation `CA<N>` and the details
  `CD<N>`..`CD1` in a new sheet.

## Tried as a user

Command line, on a 4 x 6 matrix: decompose, then reconstruct into the same book; 3 x 5 (odd) refused with "needs an even length";
1 x 6 refused ("needs at least 2 points"); `--wavelet bogus` refused and listed; a constant 5 (2 x 4, db2) gives approximation 10 and
spread 0. Missing values are refused in the core tests (`matrix_wavelet2d.rs`, `wavelet2d.rs`), not typed in the app.

## Left

- The Continuous Wavelet outputs have no command-line or script option (`argos analyze continuous-wavelet` and Origin's `upf`, `mcoef`
  are not wired to them); the MCP route is the same as the command line's.
- No contour plot for the coefficient matrix: the heat map is the image plot.
- The 2D window's Wavelet Type is set in the window only; `argos matrix wavelet2d` takes `--wavelet`.
- MCP has no route for the 2D items (no neighbouring matrix tool has one).
- Not checked against Origin: the pseudo-frequency of DGauss and Mexican hat, and of Morlet wave numbers other than 5 (same rule);
  Origin's `mdwt` missing values and length limits; the labelling of `ch` and `cv` against Origin's diagram (`Algorithm_DWT2.webp`).
- The pseudo-frequency of DGauss and Mexican hat, and of Morlet wave numbers other than 5, is the same rule and not checked against Origin.
- Not measured: Origin's `mdwt` missing values and length limits; the labelling of `ch` and `cv` in Origin's diagram (`Algorithm_DWT2.webp`
  was not compared); the 2D window has no extension choice (Argos uses periodic, as the page says).
