# T642: Graph Maker Panel slot

**Status:** done 2026-12-03 (Claude Windows "claude:3", graphing "Graph Maker"). Left item of T641; Sheaf's own
layout (Origin 2016 has no Graph Maker).
**Size:** S.

## What it does

The Graph Maker's Panel box picks a column whose categories make the panels: rows are split by panel category (and by
group category inside it, with a Group), and the graph has one panel per panel category that has rows, in a
near-square grid (`Project::plot_panels`, `PanelLayout::grid`). Without a Group the legend names the panel category.

## Left

- Dragging columns into the slots (the live preview: T643).

## Tests

- `crates/core/src/graph_maker.rs`: `a_panel_column_makes_one_panel_per_category` (panels with groups inside, and
  panels alone).
- `crates/app/src/app/ui_tests/notes_window.rs`: `the_graph_maker_makes_a_graph_from_its_slots` (the panel graph).
