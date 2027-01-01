# T840: Means Plot of the ANOVAs; Grouping Letters for three-way and repeated measures ANOVA; numbers too large to square are refused

**Status:** done 2026-12-27, not measured (the layouts and titles are Argos's; the three-way standard error is Origin's, `docs/spec/statistics.md` section 25).

Size: M

## Goal

1. **Means Plot** (line and symbol graph of the group means with error bars) for the one-way, two-way, three-way and one-way
   repeated measures ANOVA.
2. **Grouping Letters Table** for the three-way ANOVA and both all-within repeated measures ANOVAs (T833 built it for one-way and two-way).
3. One-way ANOVA refuses numbers whose squares do not fit a double, instead of giving a wrong result.

All off by default: without them every output stays exactly as today.

## Origin facts (OriginLab's published help, nothing measured)

Pages: docs.originlab.com/origin-help/ + onewayanova-dialog, twowayanova-dialog, threewayanova-dialog, onewayrmanova-dialog,
twowayrmanova-dialog, rmanova-resultinterpret.

- [documented] One-way, Plots tab: "Means Plot (SD as Error)" and "Means Plot (SE as Error)" are two separate boxes.
- [documented] Two-way and three-way: one box "Mean Plot", "the means plot for main effects and interactions".
- [documented] One-way repeated measures: "Means Plot (SE as Error)", a line + symbol plot of means and SE of the levels.
  Two-way repeated measures ANOVA has no such plots (rmanova-resultinterpret).
- [documented] "Grouping Letters Table" is a box of the three-way, one-way RM and two-way RM windows too. Same letter: no
  significant difference; different letters: significant.
- [documented] If a factor is Set as Categorical the plot follows the categorical order. (Left out, see below.)

Not documented, so **Argos's choice**:
- Order on the X axis: the report's level order (first appearance). X positions 1, 2, 3, ..., the level names as tick labels.
- Error bars: SD or SEM of the numbers of that group or cell itself (not from the error mean square). A group of one number has
  no error bar. For repeated measures: `RmLevel::se`.
- Two-way and three-way offer SD or SE; SE is the start value of the list. One graph per effect that is in the model:
  - main effect: one line, no legend;
  - A*B, A*C, B*C: X = levels of the first factor, one line per level of the second one, legend with "<factor> = <level>";
  - A*B*C: X = levels of A, one line per B/C cell ("<B level> / <C level>").
  More than 30 lines: no graph for that effect, and a note says so.
- X title = factor name; Y title = "Mean" and the unit in brackets if there is one. Graph long name "Means Plot (SE as Error): <effect>".
- Plot data: one block at the very end of the report sheet per graph (Origin uses a sheet of its own).
- Letters: one table per method and effect, title "Grouping Letters (<method label>): <effect>" (one-way RM: "Grouping Letters (<method label>)").

## What the code has

- `crates/core/src/analysis/anova_extras.rs`: `AnovaExtras` (field `letters`), `add_letters(title, names, means, units, pairs, label, alpha, on_sheet, notes)`.
- `crates/core/src/analysis/statistics.rs`: `struct Output {table, on_sheet, notes, plots, comparison_pairs}`, `label_column`,
  `number_column`, `fn anova` (calls `pooled_anova` or `welch`, then `add_blocks`), `two_way_anova` (names `levels_a`, `levels_b`,
  `name_a`, `name_b`, `name_ab`, `r.levels_a`, `r.levels_b`, `r.cells`; cell index = a * number of B levels + b), `GROUPING_LETTERS_DUNNETT`.
- `crates/core/src/analysis/anova3.rs`: `three_way_anova`; `r.stats_of(effect)` gives N, mean, sd, sem of each level or cell; closures
  `effect_name`, `level_name`; the loop "Means comparisons" calls `r.compare(e, method, alpha)` for A, B, C, A*B.
- `crates/core/src/analysis/rmanova.rs`: `rm_anova`; `r.level_stats(term, alpha)`, `r.compare_with_control` (one-way),
  `r.compare_factor` (two-way). The mixed design returns early through `rmmixed::mixed`.
- `crates/core/src/analysis/dist.rs`: `XyGraph`, `GraphPlot`, `Look` (`x_ticks`, `x_range`, `y_errors`, `no_legend`, `legend_top_left`, `title`).
  `manhattan.rs` shows how `x_ticks` is filled. `analysis.rs`: `Project::xy_graph` draws one; `analyze_to` has the variables
  `xy_graph` and `more_xy_graphs`. All positions in an `XyGraph` are positions in `on_sheet`.
- `crates/calc/src/anova.rs`: `enum AnovaError`, `anova_one_way`, `centred`.

## Steps

1. **calc.** `AnovaError::OutOfRange`, text "the numbers are too large or too small for sums of squares; divide or multiply them by a
   constant first". In `anova_one_way`, after `numbers` is built: d = the largest |deviation| from the mean of all numbers. Return the error if d
   is not finite, d > 1e150, or 0 < d < 1e-150. Leave `sums_of_squares` alone (western, k-means and Welch use it).
2. **core, options.** `pub enum MeansError { Sd, Se }`. New field `means_plots: Vec<MeansError>` in `AnovaExtras`, `ThreeWayAnovaSpec` and
   `RmAnovaSpec` (default empty); new field `letters: bool` in the last two (default false).
3. **core, graph.** New field `graphs: Vec<super::dist::XyGraph>` in `statistics::Output` (add `graphs: Vec::new()` to the existing literals).
   New file `crates/core/src/analysis/means_plot.rs` with one function
   `add(effect, x_name, x_levels: &[String], lines: &[(String, Vec<calc::SampleStats>)], errors, units, on_sheet, graphs, notes)`.
   For each entry of `errors` it appends: a label column "Means Plot (<SD|SE> as Error): <effect>" with the level names, a number column
   "Position" (designation X) 1..k, then for every line a Y column "Mean" (comment = line name) and a YError column "SD" or "SE". It pushes an
   `XyGraph` with `PlotKind::LineSymbol`, linear axes, `x_ticks`, `x_range` (0.5, k + 0.5) and `y_errors`. A NaN mean stays a gap.
   Call it **after** everything else has been added to the sheet, so no existing column moves.
4. **core, calls.** End of `anova` (works for Welch too: use `r.groups`; effect "Factor", or the factor column's name for indexed data if
   it is at hand), end of `two_way_anova` (A, B, and A*B with interaction), end of `three_way_anova` (A, B, C and the interactions in `spec.terms`),
   end of `rm_anova` for the one-way design (Se only, `sem` from `RmLevel::se`). `analyze_to`, arms `Tool::Anova` (inside the group with
   `statistics::run`), `TwoWayAnova`, `ThreeWayAnova`, `RmAnova`: first graph to `xy_graph`, the others to `more_xy_graphs`.
   Refusals: Sd for repeated measures; any means plot for the two-way repeated measures ANOVA ("Origin offers the means plot for the one-way design only").
5. **core, letters.** In the comparison loops of `anova3.rs` (A, B, C, A*B) and `rmanova.rs` (one-way: the levels; two-way: factor A and factor B), after that
   method's comparison block, call `add_letters` with the untouched list `compare` returned. Dunnett: only the note `GROUPING_LETTERS_DUNNETT`.
   Two-way RM cells and the mixed design: no table, note "Grouping letters are not made for <the cells | the mixed design>."
6. **CLI** (`crates/ops/src/args.rs` `AnovaExtraArgs`, `args/tool.rs` `Anova3` and `Rmanova`, `cli_analyze.rs`): `--means-plot sd,se`
   (list of values) for all four commands, `--letters` for `anova3` and `rmanova`. MCP passes options through: add a bridge test only.
7. **Window.** `dialogs/anova_options.rs`: a "Plots" tab (add to `tabs()`) with the two boxes for one-way; for two-way one box "Mean Plot" and a list
   SD / SE. `dialogs/stats3_options.rs`: tab "Mean Plot" with the same, and the letters box in "Means Comparison".
   `dialogs/rm_options.rs`: the letters box in "Means Comparison"; for one-way a tab "Plots" with "Means Plot (SE as Error)".
   Letters box grey with no method ticked, or with only Dunnett.
8. **Docs.** statistics.md: new 2.6 (means plot) and 2.5 (letters now also here; correct "Not built"), the "Not built" lines of 25 and 26; parity
   row "ANOVA"; delete the 1e154 line in `docs/tasks/origin-comparison-open-points.md`; task row and brief.

## Reference numbers (scipy and numpy, not Argos)

**One-way** P = 10,11,12,13; Q = 12,13,14,15; R = 14,15,16,17.5. Mean / SD / SE:
P 11.5 / 1.290994449 / 0.6454972244; Q 13.5 / the same two; R 15.625 / 1.493039406 / 0.7465197028.

**Two-way** A = x (9 rows) then y (9); B = p,p,p,q,q,q,r,r,r in each; data 10,11,12, 12,13,14, 15,16,17, 11,12,13.5, 13,15,16, 20,21,22.5.
| | mean | SD | SE |
|---|---|---|---|
| x | 13.33333333 | 2.34520788 | 0.78173596 |
| y | 16 | 4.190763654 | 1.396921218 |
| r | 18.58333333 | 3.006936425 | 1.227576655 |
| x/p | 11 | 1 | 0.5773502692 |
| y/q | 14.66666667 | 1.527525232 | 0.8819171037 |

The A*B graph has two X positions (x, y) and three lines (p, q, r).

**Three-way**: the 24 rows in the test function `project()` of `anova3.rs`. Error mean square 0.46748135375, 12 degrees of freedom. Tukey, 0.05.
- A: L2 17.47124167 "A" (SE 0.4548044621); L1 15.63485 "B" (SE 0.2961543671)
- B: L1 16.9818 "A"; L2 16.67195 "A"; L3 16.0053875 "B" (p of L1-L2 0.4313135753, L2-L3 0.04269433148)
- C: L2 16.99234167 "A"; L1 16.11375 "B"
- A*B (A / B): L2/L2 18.6539 "A"; L2/L1 17.436025 "B"; L1/L1 16.527575 "BC"; L2/L3 16.3238 "BC"; L1/L3 15.686975 "CD"; L1/L2 14.69 "D"
- A*B*C cell L2/L2/L2: mean 20.3492, SE 0.1113. The A*B*C graph has 2 positions and 6 lines. All seven effects: 7 graphs.

**One-way RM**: `ROWS` in the tests of `rmanova.rs`. Tukey (error DF 21):
L3 23.5749875 "A" (SE 0.8353881188); L2 22.4107625 "AB" (0.9448137968); L1 21.2160375 "BC" (0.5913771823); L0 19.7507375 "C" (0.9602521198).

**Two-way RM**, 2 x 2 from the same rows (`project(true)`), interaction on, Tukey: A: a1 22.992875 "A", a0 20.4833875 "B"
(p 0.0005082538521); B: b1 22.3955125 "A", b0 21.08075 "B" (p 0.01554125909).

**Refusal**: groups (1e160, 2e160, 3e160) and (5e160, 6e160, 8e160) give the error; the same times 1e-320 too; times 1e-60 (numbers near 1e100)
gives the F of 1,2,3 and 5,6,8. Three equal numbers per group still work as before.

## Tests

`crates/core/tests/it/anova_extras.rs` (plot data, number of graphs, error bar columns, letters, refusals, a report without the new options has the same
columns as before), `crates/calc` for step 1, CLI in `crates/cli/tests/it/analyze.rs`, MCP in `crates/mcp/tests/it/analyze_bridge.rs`, window in
`crates/app/src/app/ui_tests/anova_extras.rs`. One undo removes the sheet and all graphs. The Multiple Comparisons Plot still works on a report with a means
plot. Edge cases: one number in a cell, 31 lines, text and number levels.
Look at pictures of a one-way and an A*B means plot.

## Don't

Do not change existing columns or numbers. Do not write "measured". Do not add the plots to the two-way RM ANOVA.

## Left out

Bar Chart, Box Chart, Residual Plots; the Means Comparison Plot of the three-way and repeated measures ANOVA (built for the one-way and two-way ANOVA, `statistics.md` 2.6); the categorical order of levels; letters for cells of the two-way RM and the mixed design;
Dunnett for the cells of the two-way RM (A and B: built in T771); an ANOVA of numbers beyond 1e150; a separate plot-data sheet.
