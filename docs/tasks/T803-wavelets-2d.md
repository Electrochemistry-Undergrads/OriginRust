# T803: Wavelets: pseudo-frequency, Multi-Scale DWT, 2D Decompose and Reconstruction

**Status:** part built on `wip/T803-wavelets-2d` (2026-12-26): calculation of the pseudo-frequency, Multi-Scale DWT (calc, core,
CLI), 2D decomposition and reconstruction (calc). Not built: the windows, the menu items, the matrix and the image plot.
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

## Left

- Continuous Wavelet window: the "Use Pseudo-Frequency" check box and its Pseudo-Frequency column (Origin puts it in the source sheet;
  Argos has no such write yet), and the "Coefficient Matrix" check box with its matrix book and image plot (contour or colour fill).
- Menu items and windows for Multi-Scale DWT and 2D Decompose / Reconstruction; their CLI and MCP routes (`dwt2` needs a matrix input and
  output in `argos analyze`).
- The pseudo-frequency of DGauss and Mexican hat, and of Morlet wave numbers other than 5, is the same rule and not checked against Origin.
- Not measured: Origin's `mdwt` missing values and length limits; the labelling of `ch` and `cv` in Origin's diagram (`Algorithm_DWT2.webp`
  was not compared); the 2D window has no extension choice (Argos uses periodic, as the page says).
