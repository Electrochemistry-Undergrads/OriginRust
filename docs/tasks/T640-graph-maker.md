# T640: Graph Maker (first slice)

**Status:** done 2026-12-03 (Claude Windows "claude:3", graphing "Graph Maker"), first slice. Origin 2023's Graph
Maker; Origin 2016 has none, so the layout is Sheaf's own. Source: origin-2026-2027-gaps.md, "Graph Maker additions":
"the Graph Maker itself is not built".
**Size:** M (this slice S).

## What it does

Plot > Graph Maker (by Columns)... opens a window over the active sheet's columns with X, Y, Color and Size boxes and
a plot type (Scatter, Line, Line + Symbol, Column). Create Graph makes the plot type's graph of the Y columns, each
plot taking the chosen X, colour-map column and size column (`Project::graph_maker`), in one undo step.

## Left

- A Group slot (one plot per category), Panel slots, a live preview, dragging columns into slots, more plot types.

## Tests

- `crates/core/src/graph_maker.rs`: `the_slots_make_the_graph` (X, two Y, colour; no Y and text colour refused).
- `crates/app/src/app/ui_tests/notes_window.rs`: `the_graph_maker_makes_a_graph_from_its_slots` (menu, slots, Create).
