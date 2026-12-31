# T142: Gadgets > FFT

**Status:** done 2026-11-18 (graphing "FFT gadget"); measured against Origin and matched 2026-12-08: the range opens
over X 0 to 10 and takes the rows strictly inside, the spectrum is shown in a floating FFTPREVIEW window (Rescale, Log
Scale, Keep DC Offset), and the menu is Origin's list (Expand to Full Plot(s) Range and Preferences work). Done
2026-12-31 (in the same way on all range gadgets whose menu lists them, not Integrate): Change Data and Fix ROI
Position work in FFT, Differentiate, Interpolate, Quick Sigmoidal Fit and Quick Peaks, and Expand works in the last two
(it already worked in the other three); see graphing.md "Range gadgets". Left: the QkFFT workbook and sheet, All Plots
and Select... (grey in FFT, Differentiate and Interpolate), themes.
**Size:** S. **Source:** greyed inventory package B9 (Gadgets > FFT...).
**Spec:** `docs/spec/graphing.md` ("FFT gadget").

## Done when

The menu item opens the gadget, it shows the spectrum of the rows inside its range live, the inventory no longer
lists the item, and fmt, strict Clippy and the tests pass.
