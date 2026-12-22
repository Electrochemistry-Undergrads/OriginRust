# T643: Graph Maker live preview

**Status:** done 2026-12-03 (Claude Windows "claude:3", graphing "Graph Maker"). Left item of T642; Argos's own
layout (Origin 2016 has no Graph Maker).
**Size:** S.

## What it does

The Graph Maker window draws the graph its slots would make: `Project::graph_maker` on a copy of the project, rendered
small through the export path, re-drawn only when the slots, the plot type or the project change. When the slots
cannot make a graph it says why. The project gets nothing from the preview.

## Left

- (Dragging columns into the slots: T644.)

## Tests

- `crates/app/src/app/ui_tests/notes_window.rs`: `the_graph_maker_makes_a_graph_from_its_slots` (a named preview
  picture, no graph added by it).
