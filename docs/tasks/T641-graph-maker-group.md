# T641: Graph Maker Group slot

**Status:** done 2026-12-03 (Claude Windows "claude:3", graphing "Graph Maker"). Left item of T640; Argos's own
layout (Origin 2016 has no Graph Maker).
**Size:** S.

## What it does

The Graph Maker's Group box picks a column whose categories (cells as text, first-appearance order, empty cells left
out) split the rows into a new sheet of the book: per category and Y an X column, the Y column `Y: category`, and the
category's Color and Size values. The graph has one plot per Y and category; the source columns are unchanged.

## Left

- A live preview, dragging columns into the slots (Panel slots: T642).

## Tests

- `crates/core/src/graph_maker.rs`: `a_group_column_splits_the_rows_into_one_plot_per_category`.
- `crates/app/src/app/ui_tests/notes_window.rs`: `the_graph_maker_makes_a_graph_from_its_slots` (the grouped graph).
