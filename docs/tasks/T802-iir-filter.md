# T802: IIR Filter as Origin: order, ends, outputs and Apply Filter

**Status:** done 2026-12-25, except the points under "What is left".
**Size:** M.

## Goal

The comparison with Origin (suite `dfilter`) left 24 known cases: band pass and band stop filters and every
forward-backward run gave other numbers. The IIR Filter window also had other defaults than Origin's, wrote no sheet with
the filter, and there was no way to apply a filter that stands in a sheet. Decimation refused its FIR filter at factor
times X step = 0.5.

## Origin facts

Measured in Origin 2016 (`tools/origin-ref/cases/dfilter.json`, 32 cases, Fs 100 Hz, order 4; decimation probes p12 to
p18), and what follows from the numbers:

- The order of a band pass or band stop filter is its number of poles.
- Forward-backward filtering takes the second-order sections one after the other. Each one extends the signal by an odd
  reflection of 6 points at both ends, runs forward and backward from the steady state of the first value, and drops the
  extension. The section with the poles closest to the unit circle is the last.
- The decimation FIR filter at factor times step 0.5, order 30, is `(1 + 2 cos(4 pi n / 31) - 2 sin(4 pi n / 31)) / 31`,
  `n = 0..30`, in both passes in place of the 31-point average.

From OriginLab's pages (X-Function pages `dfilter`, `dfilterapply` and `dfilterfcf`, the help pages IIR Filter Dialog and
IIR Filter Algorithm, the IIR Filter tutorial) and their pictures:

- The window opens with Minimum and SOS Matrix ticked and shows the order 13; the X-Function's default is order 10.
- The automatic pass and stop frequencies: low pass 0.2 and 0.4 of the Nyquist frequency (they give 13); band pass 0.2 and 0.4
  against 0.1 and 0.6 (marked in a picture).
- Output Results: SOS Matrix, Zeros Poles and Gain, State-Space Form, Coefficients. An SOS matrix has 7 columns in an example,
  the coefficients 2, the state-space form of order 13 has 14.
- Butterworth: the attenuation at the cutoff frequency is fixed at 3 dB.
- `dfilterapply`: a filter as `sos` or `coef` from columns, `filtfilt`; no menu item.

## What it does now

- IIR Filter gives Origin's numbers in all 32 cases, so the suite has no known case left.
- The window opens with Minimum and SOS Matrix ticked and shows the order that Minimum gives, or why there is none. The
  command line and MCP keep the order 10 and write no sheets unless asked (`--sos`, `--zpk`, `--state-space`,
  `--coefficients`).
- Each ticked form goes to a sheet of its own in the input's book. With Recalculate the sheets follow the input.
- New: Signal Processing > Apply IIR Filter..., `argos analyze iir-apply` and MCP `iir_apply`. The filter is an SOS matrix
  (6 columns, or 7 with the gain) or a numerator and a denominator, from any sheet; on the command line also from
  another file. A filter that is not stable is applied one way with a note.
- Forward-backward filtering whose ends are larger than the signal (many or sharp sections) is said in a note.
- A recalculation or a second run of the window keeps the filtered column and the sheets in place, also when their
  columns were renamed. With several inputs each sheet names its inputs in its comment and is taken over only for
  them, also after short names changed or were exchanged; when the X steps change which inputs share a filter, the
  sheets are made anew, and what read them says so.
- A filter column name that is the short name of one column and the long name of another (headers b, a) is refused.
- An odd order for band pass or band stop is an error; before, order n made a filter with 2n poles.
- Files saved before keep their results: a run without the new mark `origin_rules` is repeated with the old rules.
- Decimation runs the FIR filter at factor times step = 0.5 with order 30.

## How it was checked

- `crates/calc/tests/it/origin_cases.rs`: the 32 cases of the suite `dfilter`, relative tolerance 1e-9.
- `crates/calc/src/iir.rs`: the orders 13 and 10 and the zeros of the pictures; the state-space form against the impulse
  response, orders 1 to 13; the rules of old files. `crates/calc/tests/it/scipy_filters.rs`: designs against scipy as before.
- The sections of band pass filters with an odd prototype (elliptic and Chebyshev II) against scipy, forward-backward.
- `crates/calc/src/iir_model.rs`: a filter applied from its numbers against the direct run; refusals; stability.
- `crates/calc/src/decimate.rs`: the three recorded values, the sum and the centre weight, factor 2 at step 0.25.
- `crates/core/src/analysis/filters.rs`: the sheets, applying them again, following changes, old links.
- `crates/cli/tests/it/analyze_filters.rs`, `crates/mcp/tests/it/new_sheet.rs`, `crates/app/src/app/ui_tests/iir_filter.rs`: the
  command line, MCP and the two windows, with a filter file whose numbers are scipy's.

## Not measured

- The names and the layout of Origin's sheets. The state-space form is not unique; Argos chains the sections.
- The automatic pass and stop frequencies of high pass and band stop (Argos mirrors the pairs of the pictures) and all automatic
  cutoffs (a quarter and three quarters of the Nyquist frequency).
- Odd orders: the place of the section of order 1 in forward-backward filtering, and odd orders for bands.
- Forward-backward filtering with orders other than 4: the rule of the sections and ends is taken to hold for all.
- The pairing of zeros and poles for more than two sections (Argos pairs as scipy does).
- Forward-backward filtering with coefficients: Argos extends by `3 (n - 1)` points for `n` coefficients.
- Signals of 6 points or fewer, missing values, unevenly spaced X.
- Decimation's kernel in the last rows; the recorded values are the first three of one signal.

## What is left

- `dfilterfcf` (filters in files) and the preview panels of the window.
- The decimation FIR filter at factor times step below 0.5, and at 0.5 with another order: Argos refuses it. Only the
  centre weights are known (13/31 at 0.25, 33/31 at 0.1). This settles it in Origin: 121 rows with X = 0, s, 2s, ... and
  Y = 0 except 1 in row 61, `decimate d:=1 filter:=fir order:=N`, and all 121 values of the result with 17 digits, for s
  = 0.5, 0.4, 0.25, 0.1, 0.05 with N = 30 and s = 0.5, 0.25 with N = 10. The result is the kernel convolved with its own
  reversal, which gives the cosines and their weights.
