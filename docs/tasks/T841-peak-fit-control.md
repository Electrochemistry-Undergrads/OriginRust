# T841: Multiple peak fit: shared widths and shapes, fixed parameters, start value and bounds of single parameters

**Status:** claimed 2026-12-27 (cloud session, `claude/sleepy-brown-d0b0im`).

Size: M

## Goal

The multi-peak fit (Peak Analyzer goal Fit Peaks, Multiple Peak Fit, `argos analyze peaks --fit`, MCP) can
1. **share** widths or shape parameters between peaks, for all peaks or for chosen groups of peaks;
2. hold the **baseline, peak centres or peak widths fixed**, or any single parameter;
3. set the **starting value and bounds of a single parameter** (command line and MCP).

Without the new options every number stays exactly as today. Preset Bounds by difference or percentage exist already (T800): keep them.

## Origin facts (OriginLab's published help, nothing measured)

Page: docs.originlab.com/origin-help/peakanalyzer-fitpara-dialog/ ("Peak Fit Parameters", opened with the Fit Control button of the Fit Peaks page).

- [documented] Column Share: 0 = not shared; a non-zero number is a group. "All parameters with the same group number will share the same value during the fitting process."
- [documented] "Apply Same Share to All" gives the parameters with the same prefix ("xc_1", "xc_2") the same share state.
- [documented] Column Fixed: "If a parameter is fixed, its value will stay unchanged during the fitting process." Bounds tab: a lower and an upper value per parameter.
- [documented] Three lock buttons under the list fix or release the baseline parameters, the peak centers and the peak widths.
- [documented] By default "Fit until converged" holds the centers for the first 20 iterations. Argos does not (left out).
- fit-multipeakfit-tool: sharing and bounds of the Multiple Peak Fit are set in NLFit, which Argos does not open from there.

**Argos's choices**
- A group holds peaks of the same function only. Its parameters of that kind (width role, or shape role) are one parameter of the fit:
  named after the group's first peak, started at the mean of the peaks' own starting values, counted once in the degrees of freedom.
- Amplitudes and centres are never shared.
- A fixed centre is the parameter `xc` at its starting value: the found or picked centre (Gauss, Lorentz, Voigt).
- Peaks are numbered as in the result table. Parameter names are those of `PeakShape::param_names`: `y0`, `m`, `xc1`, `w1`, `A2`, `wG2`, `w1__2`.
- Order: starts of the search, then sharing, then preset bounds, then single values, then single bounds, then fixing.

## What the code has

- `crates/fit/src/multipeak.rs`: `MultiPeak::new(shapes, baseline, starts, halves, bounds)`, private `build(...)`. A peak's parameters are a list of
  **indices** into the parameter vector, so sharing is: the same index in two peaks. `ConsGaussian` already does it: see the variable `shared` in `build`.
  `PeakBounds`, `PeakShape::params()` gives (name, `Role`) with `Role::{Center, Width, Amplitude, Shape}`.
- `crates/fit/src/nlsf.rs`: `ParamSpec {name, initial, lower, upper, fixed}`. A fixed parameter gets standard error 0. `lower > upper` is refused.
- `crates/core/src/analysis.rs`: `PeakFitSpec` (serde; saved in `peak-themes.json`), its `of()`, and the fit in the peak chain, where
  `MultiPeak::new` is called and then `with_initial("y0", y0)` and `with_initial("m", m)`.
- `crates/core/src/analysis/peakresults.rs`: `ParameterRows::add` (sheet `Peak_Parameters`) goes by `model.indices(k)`, so shared parameters come out right.
- `crates/ops/src/peak_options.rs`: `PeakResultArgs`, helper `two`. `crates/ops/src/cli_analyze.rs` (about line 1082) and
  `crates/app/src/dialogs/analysis.rs` (about line 2660) build `PeakFitSpec` with all fields.
- Windows: `crates/app/src/dialogs/peak_results.rs` (`bounds_group`, `properties_group`), `crates/app/src/dialogs/multipeak.rs` (`request`, the "Get Points" window).

## Steps

1. **fit.** In `multipeak.rs`:
   ```rust
   pub enum ShareGroups { None (default), All, Groups(Vec<Vec<usize>>) }   // peak numbers from 1
   pub struct PeakControl {
       pub share_widths: ShareGroups, pub share_shapes: ShareGroups,
       pub fix_baseline: bool, pub fix_centers: bool, pub fix_widths: bool,
       pub values: Vec<(String, f64)>, pub fixed: Vec<String>,
       pub lower: Vec<(String, f64)>, pub upper: Vec<(String, f64)>,
   }
   ```
   (derive serde, `Default`, `PartialEq`, `Clone`, `Debug`; `is_default()`). `MultiPeak::with_control(shapes, baseline, starts, halves, bounds, control)`;
   `new` calls it with the default control. `All` = one group for each function that occurs at least twice.
   Give `build` the groups: a peak that is not the first of its group takes the first one's index for the parameters of that role.
   ConsGaussian keeps its own rule and may not be in a width group. Limits of a shared parameter: those of `shape.bounds` for the mean start.
2. **fit.** `MultiPeak::apply(&mut self, control)` for values, single bounds and fixing; core calls it **after** the starts of `y0` and `m` are set (set them on
   `model.func`, not on a copy). Preset bounds and a single bound on the same parameter: the single one wins.
3. **Refusals**, each naming the parameter or peak: a name that does not exist (list the names); a name that belongs to a shared parameter but not to
   its first peak ("w2 is shared with w1; use w1"); a peak number outside 1..n; a peak in two groups; a group with one peak or with different
   functions; a number that is not finite; a lower bound above the upper one; a start or fixed value outside its bounds or, for a width, not
   above 0; every parameter fixed. Shapes without a shape parameter (Gauss, Lorentz, Voigt) with `share_shapes: All`: nothing to share, note, no error.
4. **core.** `PeakFitSpec.control: Box<PeakControl>` with `#[serde(default, skip_serializing_if = "PeakControl::is_default")]`, so old theme files load.
   With a control that is not the default also write the `Peak_Parameters` sheet, with two more columns at its end: "Fixed" (0/1) and "Shared with peak" (number of the
   group's first peak, else empty). Without control the sheet keeps its six columns. Note, for example: "Widths shared by peaks 1, 2; centres fixed."
5. **CLI** (`PeakResultArgs`, all `requires = "fit"`): `--share-widths [all|1,2;3,4]` and `--share-shapes [...]` (no value = all), `--fix baseline,centers,widths`
   (list; also single names such as `w2`), `--param NAME=VALUE` (start; repeatable), `--lower NAME=VALUE`, `--upper NAME=VALUE` (repeatable).
   `--fix w2 --param w2=1.4` holds it at 1.4. MCP: the same names; add them to the peaks schema if the options are listed there (grep `width_bounds`).
6. **Window.** A group "Fit Control" on the Fit Peaks page of the Peak Analyzer (own function in `peak_results.rs`) and in the "Multiple Peak Fit" setup window:
   boxes "Share widths", "Share shape parameters" (grey if no chosen function has any), "Fix baseline", "Fix peak centers", "Fix peak widths". The same small widget for both.
7. **Docs.** analysis-tools.md 11.10 (new paragraph, last words of "Not done") and 11.3; parity row "Multiple peak fit"; task row and brief.

## Reference numbers (scipy `least_squares`, not Argos; relative 1e-6 for values, 1e-4 for errors)

x = 0, 0.1, ..., 8.0 (81 points, i = 0..80), G = Origin's Gauss, `G(x,xc,w,A) = A/(w sqrt(pi/2)) exp(-2((x-xc)/w)^2)`,
y = round(0.5 + G(x,3,1.2,4) + G(x,5,1.5,3) + 0.03 sin(7 i) + 0.02 cos(3 i^2), **4 decimals**) (the angles in radians; y[0] = 0.52, y[1] = 0.4999, y[30] = 3.2153).
Function Gauss, constant baseline, no baseline of the search, `centers` = 3 and 5.

| case | RSS, dof | y0 | xc1 | w1 | A1 | xc2 | w2 | A2 |
|---|---|---|---|---|---|---|---|---|
| free | 0.04086009414, 74 | 0.5011117738 | 3.002352897 | 1.199772407 | 4.007843602 | 5.002417739 | 1.49513823 | 2.991519184 |
| share widths | 0.1948408829, 75 | 0.5087314811 | 3.045226823 | 1.295015036 | 4.297018096 | 5.069679984 | (w1) | 2.640565967 |
| centres fixed, y0 fixed at 0.5 | 0.04108704988, 77 | 0.5 | 3 | 1.197984698 | 4.001496119 | 5 | 1.501783333 | 3.005474626 |
| w1 = w2 = 1.3 fixed | 0.1954710296, 76 | 0.5063145003 | 3.045093106 | 1.3 | 4.309498003 | 5.071754709 | 1.3 | 2.647664556 |
| w2 fixed at 1.4 | 0.0670622702, 75 | 0.5101701628 | 3.020000644 | 1.223444988 | 4.095868078 | 5.026237608 | 1.4 | 2.830076387 |
| w2 upper bound 1.4 | 0.0670622702 | 0.5101701628 | 3.020000644 | 1.223444988 | 4.095868078 | 5.026237608 | 1.4 | 2.830076387 |

Standard errors: free w1 0.00698774, w2 0.0145395; shared width 0.00992501, xc1 0.00573474, A1 0.039486; centres and y0 fixed: w1 0.00486474, A2 0.0167452.
R² free 0.9993210234, shared 0.9967623079. Do not compare standard errors in the case where the bound is active.

## Tests

- `crates/fit/tests/it/` new file `peak_control.rs` (`mod` line in `main.rs`): the table; three peaks with the group `1,3`; PsdVoigt1 with shared `mu`; Gauss + Lorentz + Gauss with `All`
  (only peaks 1 and 3 share); each refusal.
- `crates/core/tests/it/peak_results.rs`: the sheet's new columns, an old theme without `control` loads, an unchanged spec writes no `control`.
- CLI and MCP: `--share-widths`, `--fix centers,w2`. Window: the boxes reach the spec (`ui_tests/multipeak.rs`).

## Don't

Do not change `multi_peak_function` or the parameter names and order without control. Do not touch the 28 functions or their starts.

## Left out

The parameter table of the Fit Control window with values while the fit runs, 1 Iteration, linear constraints, holding centres for the first 20
iterations, sharing of centres and amplitudes, strict bounds (<), Open NLFit, Use Peak Marker.
