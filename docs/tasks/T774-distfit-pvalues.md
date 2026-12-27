# T774: Distribution Fit shows Origin's p-values and decisions for every test

**Status:** done 2026-12-23. **Superseded in part on 2026-12-24:** the goodness-of-fit rules were then measured in Origin on
`main` (suites `distfit`, `distfit_sweep`, `distfit_edge`; `crates/calc/src/distfit_p.rs`, statistics.md 16.1) and replaced the
ones below, which came from OriginLab's page. What stays from this task: the column `SD of Estimate`, the number format of
the p-values and the check against the tutorial's table.
**Size:** S.

## Goal

Distribution Fit printed `--` without a decision for the K-S modified and A-D tests of the exponential, gamma and Weibull, and
its plain K-S p was up to 0.11 away from Origin's. The formulas were unknown. They are known now.

## Origin facts

- The rows themselves were measured before (T14; `crates/calc/tests/fixtures/origin_distfit.rs`, 14 data sets, 84 rows).
- OriginLab's page "Algorithms (Distribution Fit)" has the modified K-S and A-D statistics and their tables, and names NAG's
  `g08cbc` for the plain K-S. NAG's published page of that routine says: exact one-sided probability up to n = 100,
  limiting distribution above, doubled for the two-sided test.
- The pictures in OriginLab's tutorial "Distribution Fit" show the goodness-of-fit table and the parameter table with the
  column `SD of Estimate` for 617 numbers.
- Not on a page: above 100 numbers p is `2 exp(-2 (n + 2) D^2)`; a 0 with the exponential drops the whole first summand of
  A2. Both were found from the measured numbers.

## What it does now

- Every row has a p-value and a decision. A p outside a table is a bound, written as Origin does (`>0.15`, `<=0.01`,
  `>=0.25`, `<0.01`), and a number has Origin's digits (`0.21528`, `8.23731E-4`).
- The parameter table has the column `SD of Estimate`, after `Upper 95%`.
- An exponential fit to data with a 0 has a finite A2 and a note that says what was left out. If nothing above 0 is left,
  the row shows `--`.
- A note for the Weibull when the K-S modified test does not reject and the A-D test does (see below).
- The same in the app, `argos analyze distfit` and MCP: they share the tool. No new options.
- The Normality Test is unchanged.
- A result sheet of an older file stays as it was (Distribution Fit has no recalculation). A new run writes a new sheet,
  with the extra column, beside it.

The rules are now in `crates/calc/src/distfit_p.rs` and in `docs/spec/statistics.md`, 16.1.

## Where the page is not followed

- Weibull A-D: the factor is `1 + 0.2/sqrt(n)`. The page's `0.2/n` does not give the measured p.
- Exponential A-D between z = 0.51 and 0.95: the page's `-0.3 z^2` makes p jump. `+0.3 z^2` joins the pieces and agrees with a
  simulation. No measured row is there. The decision does not depend on it.

Two tables are followed although a simulation gives other values, because the measured numbers need them: 0.995 for the
normal at p = 0.025 (simulation 0.96), and the Weibull K-S values, which belong to Kuiper's V. That Weibull test almost never
rejects, in Origin and in Argos.

## How it was checked

- `crates/calc/tests/it/origin_distfit.rs`: all 84 measured rows, with statistic, p-value or bound to the printed digits, and
  decision. No exceptions are left. Eight p-values of the tutorial's table from the statistics printed beside them (the
  weakest: 0.45550 against 0.45539, within the rounding of D).
- The one-sided Smirnov probability against `scipy.stats.ksone` and mpmath, n = 3 to 100, 1e-11.
- Simulations with numpy: 200000 exponential samples for the A-D formula, 20000 Weibull and 400000 normal samples for the K-S
  tables.
- The sheet, the notes and the command line: tests in `crates/core/src/analysis/dist.rs` and `crates/cli/tests/it/analyze.rs`.

## Left

- The rest of the report (descriptive statistics, quantiles, means and variance tests, discrete families) is not built.
- The open questions of this task (the exponential's A-D p between z = 0.51 and 0.95, several zeros, the lowest bound of the
  gamma) were answered by the measurements; statistics.md 16.1 lists what is still open.
