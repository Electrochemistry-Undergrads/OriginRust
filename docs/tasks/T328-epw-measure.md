# T328: Measure the Peak Analyzer's End Points Weighted baseline

**Status:** measured 2026-11-21 (Claude Windows "claude:2"); rule shape found and the mode built 2026-12-15 (claude:3, branch `t328-epw2`, analysis-tools 11.7).
T318 left item / feature-parity "Baseline modes" (P0). Origin 2016's End Points Weighted (End Points(%)
default 12) interpolates straight lines through data points of the two end stretches and continues the
outer line to the ends. On smooth data the stretches' rows are known for 5, 12, 20 and 30 % (401 and 201
rows); on noisy data Origin keeps only some rows, in adjacent pairs, by a rule not found.
**Size:** S. **Spec:** `docs/spec/analysis-tools.md` 11.7. Probe: `re-workspace/scratch/baseline-als/run-epw.sh`.

## Left

- Find the anchor rule on noisy data, then build the mode. 2026-12-15 (claude:3): the mode is Origin's
  `ocmath_create_baseline_end_weighted_linear`, callable from Origin C without the dialog
  (`tools/origin-ref/epw/epw-ref.c`). Built 2026-12-15 with the rule's shape (residual against a
  floor(P)-row mean, three rows within 0.0011 x range): exact on smooth data, outliers and steps.
- Left: how Origin raises the tolerance on rippled or noisy data (Argos raises it until five rows pass)
  and how it continues the baseline beyond the outermost anchors there; the right stretch's first row
  on some curves (one or two rows earlier than Argos). Score a candidate with `evalrule.py`.
