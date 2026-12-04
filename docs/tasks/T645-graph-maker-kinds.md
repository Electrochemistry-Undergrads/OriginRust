# T645: More Graph Maker plot types

**Status:** done 2026-12-03 (Claude Windows "claude:3", graphing "Graph Maker"). Left item of T644.
**Size:** S.

## What it does

The Graph Maker's plot types add Area, Bar, Stacked Column, Histogram, Box Chart and Violin to Scatter, Line,
Line + Symbol and Column. Histograms, box charts and violins take no X column (`graph_maker::uses_x`), so with a Group
they give one box, violin or histogram per category.

## Tests

- `crates/core/src/graph_maker.rs`: `distribution_kinds_take_no_x_and_split_by_group` (a grouped box chart, and every
  kind of the list makes a graph).
