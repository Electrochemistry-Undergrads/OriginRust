# T444: Graph Slicer layer scope and Extract (rest of T406)

**Status:** done 2026-11-25 (Claude Windows "claude:work", graphing "Graph Slicer"). On a graph of several layers,
the Graph Slicer window has a Scope choice: Page, or one layer, whose plots alone are sliced. Extract applies the
slicer and copies the rows it shows of its sheet to a new workbook, which becomes active (one undo step).
**Size:** S. **Source:** T406 "Left".

## Left

- The slicer in .opj files. Computed plots read the slicer (2026-12-31, graphing.md "Graph Slicer"), except the Pareto, chord, network and UpSet graphs and the counted treemap, sunburst and alluvial Sankey, which count their whole column, and the wind rose from binned data, 3D surfaces and the solid 3D walls, ribbons and bars (graphing.md, same place). (Plot scope: T467; several slicer columns: T487.)
- The Density tab of a 2D kernel density plot (`crates/app/src/dialogs/kde2d.rs`) takes its number of points and automatic grid range
  from all rows that are not masked, not from the rows the slicer, the worksheet filter or the row range leaves.

## Tests

- `crates/core/src/slicer.rs`: Extract's rows and names, layer scope, a scope kept across new values.
- `crates/app/src/app/ui_tests/function_graph.rs`: `graph_slicer_shows_the_ticked_values_in_one_undo_step` (Extract).
