# T328: Measure the Peak Analyzer's End Points Weighted baseline

**Status:** done 2026-12-23: the whole rule (joined end stretches, adjacent average, tolerance from the
total variation grown by 1.1, end points by the trend) read from the library function and confirmed by
running it (analysis-tools 11.7); suite `epw`, 60 cases.
T318 left item / feature-parity "Baseline modes" (P0). Origin's End Points Weighted (End Points(%)
default 12) draws straight lines through data points of the two end stretches.
**Size:** S. **Spec:** `docs/spec/analysis-tools.md` 11.7. Probe: `re-workspace/scratch/baseline-als/run-epw.sh`.

## Left

- Nothing of the anchor rule. Anchors are taken on the rows as given, so rising and falling order of the
  same data give different baselines; only the anchor points are sorted by X before the end-point step
  (the library's function does that step in row order and extrapolates nonsense there). Not measured:
  what the Peak Analyzer passes to the function for falling X.
