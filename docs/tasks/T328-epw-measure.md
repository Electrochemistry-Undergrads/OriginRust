# T328: Measure the Peak Analyzer's End Points Weighted baseline

**Status:** measured 2026-11-21 (Claude Windows "claude:2"), not built: docs only.
T318 left item / feature-parity "Baseline modes" (P0). Origin 2016's End Points Weighted (End Points(%)
default 12) interpolates straight lines through data points of the two end stretches and continues the
outer line to the ends. On smooth data the stretches' rows are known for 5, 12, 20 and 30 % (401 and 201
rows); on noisy data Origin keeps only some rows, in adjacent pairs, by a rule not found.
**Size:** S. **Spec:** `docs/spec/analysis-tools.md` 11.7. Probe: `re-workspace/scratch/baseline-als/run-epw.sh`.

## Left

- Find the anchor rule on noisy data, then build the mode. 2026-12-15 (claude:3): the mode is Origin's
  `ocmath_create_baseline_end_weighted_linear`, callable from Origin C without the dialog
  (`tools/origin-ref/epw/epw-ref.c`); the smooth-data rows, the window (a fraction of both stretches),
  a single row's footprint and the ruled-out rules are in analysis-tools 11.7. Next probes: rows with
  two spikes, spikes of 2e-3 .. 1e-2 to pin the tolerance and what it is relative to, and white noise.
