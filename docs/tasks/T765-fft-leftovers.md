# T765: FFT leftovers: complex signals, windows of the inverse FFT, result graphs

**Status:** done 2026-12-23 (cloud session). The new parts are documented by Origin, not measured.
**Size:** M. **Spec:** analysis-tools 15 and 15.1.

## Goal

Analysis > Signal Processing > FFT takes a real and an imaginary column, the inverse FFT has the windows, and both make
graphs of their results.

## Origin facts

From the public pages of `fft1` and `ifft1` (the dialog, X-Function and algorithm pages; the addresses are in the spec):

- The input may be complex, in two columns or one. The spectrum type `<auto>` is one-sided for a real and two-sided for a
  complex signal; an imaginary part of zeros is a real signal.
- The inverse FFT has the windows and corrections of the FFT. No page says how they are applied. There is no option to
  undo the window of the FFT: the signal comes back only when both use Rectangle and the spectrum is two-sided.
- Result graphs: flags for each quantity in `fft1`, `plot` (amplitude and phase by default) in `ifft1`, on a graph sheet of
  the result book.
- The triangular window of an odd number of points has the half width (N+1)/2. Argos used N/2, which was measured for 8
  and 16 points only.

## What it does now

- FFT: an imaginary column in the window, `--imaginary` and MCP. A complex signal gives a two-sided spectrum, and
  one-sided is refused. A row that lacks one of the two parts is refused with its number.
- IFFT: window and correction multiply the rows of the spectrum before the transform. Undo the window of the FFT
  (`--undo-window`, Argos's own) divides the result by the window and correction of the FFT instead. Rows where the window
  is 0 stay missing, and a note names them.
- Result graphs on request, none by default: ten kinds for the FFT, five for the IFFT, one graph window each.
- Both tools can be recalculated (Manual is the default of the window, as for the other tools). The result follows both
  parts, also in a book made from an analysis template.

## What was wrong

- The phase of a frequency that is not in the signal was that of its rounding noise, and unwrapping added such angles up
  to hundreds of degrees. A part below 16 double precision steps of the largest value now counts as 0 in the phase.
- Unwrapping added up its steps and their rounding errors: a phase of 0 came out as 1.4e-14. It now adds whole turns.
- The triangular window of an odd length (also in Coherence and STFT), see above.
- One point under Hanning gave 0, and two points under Bartlett, Hanning or Blackman gave rows of zeros without a word.
  One point has the weight 1 now; two such points are refused.
- The inverse FFT took missing imaginary values at the end of a column as 0. They are refused now.

## How it was checked

- 9000 random transforms and the inverses of about 4600 of them against numpy: 1 to 1021 points, all windows and corrections,
  real and complex, units 1e-12 to 1e12, on a level of 1e6, constant, integer, zero and zero-padded signals, intervals
  1e-9 to 1e9, shifted or not, both signs. Values to 1e-13, phases modulo 360, steps of the unwrapped phase, Parseval's
  theorem to 1e-12. The inverse gives the signal back to 1e-15 of its norm, and to 1e-12 of its largest value under every
  window without small ends.
- 2500 spectra written by `argos analyze fft` and `ifft`: the numbers of the build before the change for real signals
  (differences only as listed above), numpy for complex ones.
- The noise limit: lengths 1 to 100003, primes included, against extended precision; the largest error was 8 steps.
- Tests: `crates/calc/tests/fft_reference.rs` (references by `tools/fft-ref.py`, mpmath), `crates/core/src/analysis/fft.rs`,
  `a_complex_signal_through_fft_and_back` (CLI), `a_complex_signal_goes_through_fft_and_back` (window),
  `bridged_tools_give_the_numbers_of_the_command_line` (MCP). The comparisons with Origin pass unchanged.

## Left

- To measure in Origin: one-sided for a complex signal, the window of the inverse FFT (before or after the shift is
  undone), the triangular window of an odd length, the phase of noise.
- Not built: the Gaussian and Kaiser windows, one complex column as input or output, normalized dB, RMS and squared
  amplitudes, the graph sheet in the result book.
- A one-sided spectrum cannot be inverted. As in Origin, the inverse FFT does not notice it.
- The inverse FFT still takes every selected column as a real part, also the one chosen as the imaginary part. The FFT
  leaves that one out. Select the real part alone.
- A signal more than 14 orders of magnitude below the level it lies on counts as noise in the phase column. The other
  columns show it.
