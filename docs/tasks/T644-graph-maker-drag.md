# T644: Graph Maker drag and drop

**Status:** done 2026-12-03 (Claude Windows "claude:3", graphing "Graph Maker"). Left item of T643; Sheaf's own
layout (Origin 2016 has no Graph Maker).
**Size:** S.

## What it does

The Graph Maker window has a row of column chips that can be dragged onto drop zones for X, Y, Color, Size, Group and
Panel (egui drag and drop). A drop follows the boxes' rule (`GraphMakerDialog::drop_into`): X, Group and Panel take the
column, Y adds it once, Color and Size take it only when it holds numbers, else the window says why.

## Left

- Nothing planned for the Graph Maker; more plot types could be added to its list.

## Tests

- `crates/app/src/app/ui_tests/notes_window.rs`: `the_graph_maker_makes_a_graph_from_its_slots` (the drop rule and
  the drag row; the drag gesture itself is egui's and is not driven by the test).
