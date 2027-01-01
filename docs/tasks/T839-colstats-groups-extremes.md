# T839: Statistics on Columns: Group, Combined, Extreme Values, quantile rule; Statistics on Rows: limits, percentiles

**Status:** done 2026-12-27, not measured.

Size: M

## Goal

Add five options that Origin has and Argos lacks, in core, window and command line; items 1 to 4 also in MCP:
1. Statistics on Columns: group columns (one result row per data set and group).
2. Statistics on Columns: Combined as Single Dataset.
3. Statistics on Columns: Extreme Values table.
4. Columns and Rows: choice of the quantile interpolation rule.
5. Statistics on Rows: confidence limits of the mean, custom percentiles (core, window, command line; not MCP).

With none of them chosen, every output stays exactly as today.

## Origin facts (all from OriginLab's published help, none measured here unless said)

Sources: C = https://docs.originlab.com/origin-help/descstats-dialog/ ,
R = https://docs.originlab.com/origin-help/descstatsrow-dialog/ ,
S = https://docs.originlab.com/origin-help/statistics-on-columns/ ,
T = https://docs.originlab.com/tutorials/descstats/ .

- Input Data modes (C): "Independent Columns" (each column a data set) or "Combined as Single Dataset" ("All columns will be treated as a whole").
- Group (C): several grouping columns are allowed; different values mean different groups. (S): rows with a missing group value are left out, with their data.
- Output layout (T, a picture of the next tool's dialog that reads the flat result sheet `DescStatsQuantities`): column A names the data set, column B the group value, then the quantities.
- Extreme Values (C): "the l highest and the l lowest values", l = 5 if n >= 10, else n/2; n = length of the data set.
- Index of Minimum / Maximum (C): the index in the original input data set.
- Interpolation of quantiles (C, R): applies to Q1, Q2, Q3 and the custom percentiles. p = percent/100. Sorted data x(1..n). Let n p = j + g (j whole part, g fraction); for Weighted Average Right (n+1) p = j + g.
  - Empirical Distribution with Averaging: g = 0: (x(j) + x(j+1))/2; g > 0: x(j+1).
  - Nearest Neighbor: g != 1/2: x(k), k = whole part of (n p + 1/2); g = 1/2: x(j) if j is even, x(j+1) if j is odd.
  - Empirical Distribution: g = 0: x(j); g > 0: x(j+1).
  - Weighted Average Right: (1-g) x(j) + g x(j+1), x(n+1) is taken to be x(n).
  - Weighted Average Left: (1-g) x(j) + g x(j+1), x(0) is taken to be x(1) (j from n p).
  - Tukey Hinges: m = n/2 (n even) or (n+1)/2 (n odd); k = m/2 (m even) or (m+1)/2 (m odd). Q1 = x(k) if m odd, else (x(k)+x(k+1))/2. Q2 = x(m) if n odd, else (x(m)+x(m+1))/2. Q3 = x(n-k+1) if m odd, else (x(n-k)+x(n-k+1))/2.
    The help prints x(n-k-1) for Q3 with m odd. That is a typing error (n = 5 would give Q3 = Q1). Use x(n-k+1) and say so in the spec.
- With weights, percentiles always use the weighted empirical distribution with averaging (C). The method choice then has no effect.
- Statistics on Rows (R): Lower/Upper 95% CI of Mean = mean -/+ t(1-alpha/2, n-1) s/sqrt(n); Custom Percentile(s) with a list; the same interpolation methods.
- MEASURED (already in Argos, docs/spec/analysis-tools.md section 8, `percentiles.json`, `colstats.json`): Origin's `colstats` quartiles and `ocmath_percentiles` method 0 are Empirical Distribution with Averaging. So that stays the default.

Argos's choices (the help is silent):
- n/2 for Extreme Values is rounded down; n counts non-missing values. With n = 1 there are none (the data set gives no rows).
- Extreme table: its own new sheet (name prefix `ExtremeValues`) with columns Data (text), one text column per group column, Rank (1..l), Lowest, Highest. Rank 1 is the smallest in Lowest. Highest is also ascending with rank (rank l is the maximum). Units: the data's unit when all inputs have the same, else empty.
- Groups are ordered as in Graphical Summary (numbers first, ascending; then text). Categorical order of a column is not used. Data sets come first, then groups: A/g1, A/g2, B/g1, B/g2.
- Group columns are long-named in the result by the group column's long name, or short name.
- Combined: the chosen columns are appended in the order chosen into one data set, labelled `B, C` (the input short names). Index of min/max counts in that appended list. Units kept only when all columns agree. With weights, each column's weights are appended in the same way. With groups, the rows of all columns are pooled per group (same group cells for the same worksheet row).
- Tukey Hinges defines no other percentiles: custom percentiles then use averaging, and a note says so.
- Median follows the chosen method (the help says Q1, Q2, Q3). MAD and Robust CV keep their median rule. IQR follows.
- With weights and a method other than averaging: add a note that the method is ignored.

## Where

- `crates/calc/src/stats.rs`: `quantile_origin`, `percentile_origin`, `at_position`, `quantiles_with`, `stats_with` (sets q1, median, q3, iqr). Export new items in `crates/calc/src/lib.rs` (`pub use stats::{...}`).
- `crates/core/src/analysis.rs`: `StatisticsSpec` and its `Default` (new fields `groups: Vec<ColumnId>`, `combined: bool`, `extremes: bool`, `quantile: QuantileMethod`); `RowStatsSpec` (new `confidence_limits`, `level`, `percentiles: Vec<f64>`, `quantile`; it must lose `Copy`, so add `.clone()` where the compiler asks); `statistics_table`; `row_statistics`; the arm `Tool::Statistics(spec)` in `analyze_to`; the block after the match that builds `on_sheet` from the table; `more_sheets`.
- `crates/core/src/analysis/descriptive.rs`: `StatWeights::of` and `notes`.
- `crates/core/src/analysis/summary.rs`: `GroupKey`, `compare_keys`, `MAX_GROUPS` (1000): make them `pub(super)` and reuse them. `cell_left_out` in `analysis/statistics.rs` tells if a group cell is masked or filtered.
- `crates/app/src/dialogs/descriptive_options.rs`: `DescriptiveState` (the Weighting Range combo box is the pattern for a group column picker), `spec()`, `ui()`, `row_quantities` (give it a percentiles text buffer; use `parse_percentiles` from `dialogs/analysis.rs`). `dialogs/analysis.rs`: the `Tool::Statistics` and `Tool::RowStatistics` lines.
- `crates/ops/src/args/tool.rs` (`Stats`, `Rowstats`), `crates/ops/src/args.rs` (a `ValueEnum` like `DivisorArg`), `crates/ops/src/cli_analyze.rs` (the two arms), `crates/ops/src/analyze.rs` (`Job::statistics` and `Job::Statistics`: it must now also be used when only group columns are given, and must not set weights when there are none).
- `crates/mcp/src/analysis_tools.rs`: the `"statistics"` schema and parser, and the rowstats ones.
- Docs: `docs/spec/analysis-tools.md` section 8 (replace the last "Not done" sentence), parity rows "Descriptive statistics on columns" and "Row statistics" in `docs/spec/feature-parity.md`.
- `.argos` saving: nothing to do. Statistics is not a linked (recalculating) tool, see `analysis_link.rs`.

## Steps

1. calc: `enum QuantileMethod { Averaging (default), NearestNeighbor, Empirical, WeightedRight, WeightedLeft, Tukey }` and `quantile_by(sorted, percent, method) -> f64`, with position h = n*percent/100 (that order) or (n+1)*percent/100. `Averaging` must call `percentile_origin` (and the default path of q1/median/q3 must stay `quantile_origin`). For the others treat h as whole (or g as 1/2) when within `4*EPSILON*(n+1)` of it. Clamp every index to 1..n. Empty data: NaN. Tukey: a separate function for the three hinges.
2. core columns: build a list of data sets as (label, values, weights, original row of each value, unit). Without groups and Combined it is today's loop, so results must not change. Keep each column's saved data range (`data_range`) and the row range.
3. Groups: leave out a row when any group cell is empty, NaN, masked or filtered. A group column that is also a data column is refused. More than MAX_GROUPS groups is refused. Index of Min/Max must report the position in the input column, not in the group: map the index back through the original rows.
4. Group text columns go into the result sheet right after the `Data` column (insert them into `on_sheet` after the generic block). Also put the group values into the table row label ("B: name [g=a]" style) only if the test of the sheet stays clean: the `Data` column must hold the plain data set label.
5. Extreme Values: push a `("ExtremeValues", columns)` entry into `more_sheets`. The generic "table becomes a sheet" condition is skipped when `more_sheets` is not empty (only the peak chain is excepted): extend it so Statistics still writes its table sheet first.
6. Method: apply to q1, median, q3, iqr and percentiles; weighted data keep today's rule and get the note.
7. Rows: after the existing columns add `P5`, ... then `Lower 95% CL of Mean`, `Upper 95% CL of Mean` (use `calc::mean_confidence_limits(&calc::stats(row), level)`; percentiles use `quantile_by` over the row's finite values). A row with no number gives NaN; one number gives NaN limits. These count as "a quantity chosen". Units as the other columns. Validate level (0..1) and percentiles (0..100) with the same messages as for columns.
8. Window: Input part: "Input data" combo (Independent Columns, Combined as Single Dataset), "Group" combo with tick boxes; Quantiles part: "Extreme values" box and "Interpolation of quantiles" combo with Origin's six names. Rows: confidence box with level, percentiles box, the same combo.
9. CLI `stats`: `--group COLUMNS`, `--combined`, `--extremes`, `--quantile-method averaging|nearest|empirical|right|left|tukey`. `rowstats`: `--add limits`, `--level`, `--percentiles`, `--quantile-method`. MCP options (Statistics on Columns only): `group` (strings), `combined`, `extremes`, `quantile_method`.
10. Spec and parity rows.

## Tests and reference numbers

Quantiles (checked with exact fractions; the five non-Tukey rules equal numpy.percentile with averaged_inverted_cdf, closest_observation, inverted_cdf, weibull, interpolated_inverted_cdf). Percents 25, 50, 75, 10, 90:

A = 7 1 12 4 9 15 2 20 5 10
- averaging: 4, 8, 12, 1.5, 17.5
- nearest: 2, 7, 12, 1, 15
- empirical: 4, 7, 12, 1, 15
- right: 3.5, 8, 12.75, 1.1, 19.5
- left: 3, 7, 11, 1, 15
- tukey (Q1, median, Q3): 4, 8, 12

B = 3 8 1 9 4 6 2
- averaging: 2, 4, 8, 1, 9
- nearest: 2, 4, 6, 1, 8
- empirical: 2, 4, 8, 1, 9
- right: 2, 4, 8, 1, 9
- left: 1.75, 3.5, 6.5, 1, 8.3
- tukey: 2.5, 4, 7 (IQR 4.5)

C = 11 3 5 2 8 13: tukey 3, 6.5, 11; right 2.75, 6.5, 11.5.

Extreme values: A (n = 10, l = 5): lowest 1 2 4 5 7, highest 9 10 12 15 20. B (n = 7, l = 3): lowest 1 2 3, highest 6 8 9.

Groups: y = 5, 7.5, 6, 9, 4, 11, 8, missing, 10, 3; g = a, b, a, b, a, b, a, b, (empty), b.
| group | N | Missing | Mean | SD | SEM | Min | Max | Q1 | Median | Q3 | index min, max |
|---|---|---|---|---|---|---|---|---|---|---|---|
| a | 4 | 0 | 5.75 | 1.707825128 | 0.8539125638 | 4 | 8 | 4.5 | 5.5 | 7 | 5, 7 |
| b | 4 | 1 | 7.625 | 3.400367627 | 1.700183814 | 3 | 11 | 5.25 | 8.25 | 10 | 10, 6 |

Combined: columns 1,4,2,8 and 3,9,5: N 7, mean 4.571428571, SD 2.992052966, sum 32, Q1 2, median 4, Q3 8.

Rows (95 % limits from scipy.stats.t.interval; percentiles 10, 90, 40, averaging):
| row | mean | lower | upper | P10 | P90 | P40 |
|---|---|---|---|---|---|---|
| 2, 4, 9, 5 | 5 | 0.315565877 | 9.684434123 | 2 | 9 | 4 |
| 10, 11, missing, 15 | 12 | 5.427589392 | 18.57241061 | 10 | 15 | 11 |
| 7, missing x3 | 7 | missing | missing | 7 | 7 | 7 |

Where tests go: calc: a new file in `crates/calc/tests/it/` (add `mod` in `main.rs`); core: `crates/core/tests/it/descriptive_statistics.rs` (copy its `sheet`, `run`, `at` helpers); window: `crates/app/src/app/ui_tests/descriptive_statistics.rs`; CLI/MCP: next to the existing stats tests (MCP: near the `"divisor": "ws"` test in `crates/mcp/src/tools.rs`).
Also test: defaults unchanged; `colstats.json` and `percentiles.json` still pass; the refusals.
Run `python3 tools/check.py test descriptive` and `python3 tools/check.py test colstats`.

## Done when

All numbers above pass, the window offers the options, `argos analyze stats --group g --extremes --quantile-method right` and `rowstats --add limits --percentiles 10,90` work, MCP accepts the same options for Statistics on Columns, spec and parity rows are updated, `python3 tools/check.py push` is clean.

## Don't

- Do not change the default output, column order or default rule.
- Do not write "measured" for anything from the help pages.
- Do not touch the gadgets (T812) or the box chart percentile code.
- Do not loosen existing tests.

## Left out (and why)

- Statistics on Rows: Group by column label rows, variance divisor: a different input model; separate task.
- Exclude Empty / Exclude Text Dataset, Plots tab (histograms, box charts), flat-sheet output options, dataset identifier choices: output features, not statistics.
- Categorical order of groups: needs the column's category settings; separate task.
- Statistics on Rows in the MCP server: done later as the hand-mapped `row_statistics` tool (same numbers as `rowstats`; `rowstats` is accepted as its command-line name and listed once, as `row_statistics`; the brief's "not MCP" is out of date).

## Not measured

Grouped and combined output layout and headings, group order, the extreme table (layout, rounding of n/2), all quantile rules except averaging, Tukey Q3 correction, row limits and row percentile headings. None can be checked without Origin.
