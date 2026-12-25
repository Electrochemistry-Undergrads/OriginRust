# T333: Measure the Peak Analyzer's Integrate Peaks output and limits

**Status:** measured 2026-11-21; Origin's three sheets built 2026-12-15, its limits and FWHM 2026-12-23. Left: the
automatic peak search on noisy, flat or tied tops.
Feature-parity "Peak results layout" (P0). Origin 2016's Integrate goal writes Integration_Result1
(Index, Area, AreaIntgP(%), Row Index, Beginning X, Ending X, FWHM, centre, Height),
Integrated_Curve_Data1 and Plot_Data1 into the source book. Its limits are base markers at 0.8 x the
curve's noise level (found 2026-12-23, below; the first reading was "local minima"). **Size:** S. **Spec:** `docs/spec/analysis-tools.md` 11.8.

## Left

- The automatic peak search on noisy, flat or tied tops: in 43 of 258 sets Origin reports another point
  of a top than Argos's local maximum (known entries of `cases/peakrules_int.json`, with numbers).

Done 2026-12-23: the limits are Origin's (marker height 0.8 x the noise level of a Gamma test,
analysis-tools 11.8), with the FWHM rule (including flat and tied data, where Origin's FWHM can be
no width, and negative for negative X); suite `peakrules_int`, 258 data sets, every limit, area and width
matched. There is no local-minimum or left-edge rule of its own.

Done 2026-12-15 (claude:3): the Integrate goal writes Origin's three sheets (names, columns, comments,
running-area curves and plot data; analysis-tools 11.8), branch `t333-sheets`.
