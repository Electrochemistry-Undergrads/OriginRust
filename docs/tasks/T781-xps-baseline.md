# T781: XPS, Straight Line and Min&Max baselines in the Peak Analyzer

**Status:** done 2026-12-24. Not measured in Origin.
**Size:** M.

## Goal

The Peak Analyzer had no XPS and no Min&Max baseline mode, its Straight Line had no A and B, and the smoothing default of
Asymmetric Least Squares differed from the picture of OriginLab's page.

## Origin facts

From OriginLab's published help (pages Algorithms (Peak Analyzer), XPS Baseline, Baseline Mode Page, ALS Baseline, Start
Page and Quick Start):

- Shirley and Tougaard formulas, the constant 1643, "set to 0 outside the specified range".
- XPS page: Range Row or Energy, Row 1 and Row 2, Method Shirley first, Option, Final Height, Adjustable Parameter, each
  value with Auto.
- Straight Line: A (Intercept) and B (Slope), Auto from the two end points. Min&Max: Find Peaks only,
  says the page; but Origin 2016 was seen to list it in the Integrate goal too (`analysis-tools.md` 11.6).
- The picture of the ALS page shows 0.001, 0.05, 4 and 10. Two other pictures show other numbers, chosen for their data.
- The XPS picture of the quick start page shows Origin's own curves. They settle three points that the text leaves open or
  contradicts: the baseline starts at 0 at the lowest binding energy, it does not contain the Final Height, and Tougaard is
  one pass.

## What it does now

- Baseline Mode XPS in all goals: Shirley and Tougaard with Origin's settings. Two settings are Argos's own: the end
  where the baseline starts, and whether the Final Height is added.
- Straight Line has A and B with Auto. The Auto values are shown in the window for the first input column.
- Min&Max in the goals Find Peaks and Integrate Peaks; both levels are written when both directions are searched.
- The ALS smoothing factor starts at 4 (5 before). Saved themes keep the number they stored.
- Fit Peaks fits the data less an XPS baseline.
- Command line: `--baseline shirley|tougaard|straight-line|min-max` with their options. MCP has no baseline modes of the
  Peak Analyzer, so nothing was added there.
- The rules are in `docs/spec/analysis-tools.md` 11.9.

## How it was checked

- `crates/calc/tests/it/xps_baseline.rs` with numbers from `tools/xps-baseline-ref.py` (numpy and scipy). The Shirley factor
  there comes from a root search, not from the iteration.
- The curves in OriginLab's picture were read off pixel by pixel and compared with the formulas (not kept in the repository).
  Tougaard: root mean square difference 7 on a curve up to 707; other readings of the formula 121 and 389. Shirley: 217
  on a curve up to 11884, from about 90 data points read off the picture.
- A and B of the quick start picture: 3.04082 and -0.04082.
- ALS with the new defaults against `scipy.sparse`.
- Core, command line and window tests; the window tests click the new controls.

## Left

- Not measured: which end Origin starts from on a kinetic energy scale, how many Shirley passes it makes, its integration
  rule, its Auto value of the Adjustable Parameter, and whether its peak goals keep the Final Height in the heights.
- Origin's areas and columns with Min&Max in the Integrate goal were not measured.
- Min&Max finds ripples of a flat stretch between the levels, because the height filter compares with the level. Origin's
  behaviour there is not known.
- Local Baseline (Integrate goal in Origin 2016) is not built.
- The baseline is not drawn while the settings change; Argos's Peak Analyzer has no preview graph.
