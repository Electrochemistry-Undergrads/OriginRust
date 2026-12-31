# T379: Sankey diagrams

**Status:** done 2026-11-22 (Claude Windows "claude:1", graphing 14.32), not measured (Origin 2020 feature).
Plot > Categorical > Sankey Diagram and `argos plot -t sankey [--group SOURCE,TARGET]`: flows of a value column
between the nodes of a source and a target column, stages by longest path, nodes sized by flow, curved bands in the
source's colour; `PlotKind::Sankey`, `SankeyStyle`, `argos_calc::sankey`.
**Size:** M. **Source:** HANDOFF C, origin-2026-2027-gaps "Sankey and alluvial diagrams".

## Tests

- `crates/calc/src/sankey.rs`: stages, summed links, band widths, nodes filled by their bands, cycles and bad rows.
- `crates/core/src/template.rs`: `a_sankey_plot_takes_two_text_columns_and_the_flow`.
- `crates/plot/src/sankey.rs`: bands, names, no axes in the SVG.
- `crates/cli/tests/sankey.rs`; `crates/app/src/app/ui_tests.rs`: `plot_categorical_sankey_uses_the_sheets_text_columns_and_the_flow`.
- Value labels (T379): `crates/plot/src/sankey.rs` `flow_values_writes_each_nodes_total_after_its_name_and_only_when_asked`;
  `crates/core/src/graph_style.rs` `a_sankey_style_without_flow_values_is_saved_as_before_and_an_old_file_loads`;
  `crates/cli/tests/it/sankey.rs` `flow_values_writes_the_node_totals_after_the_names_and_is_saved_with_the_plot`;
  `crates/app/src/app/ui_tests.rs` `plot_categorical_sankey_uses_the_sheets_text_columns_and_the_flow` (Flow tab, Undo).

## Left

- Crossing reduction, Plot Details pages beyond the Flow tab, `.opj` round trip. Value labels are done (T379, graphing 14.32, Flow tab and `--flow-values`, not measured in Origin).
