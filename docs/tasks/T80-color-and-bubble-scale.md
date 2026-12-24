# T80: New Color Scale, Add Color Scale, Add Bubble Scale (B3, slice 4)

**Status:** layer scales shipped 2026-11-16 (branch `color-scale`), dragging 2026-11-29, **Edit Title...** 2026-12-01,
CLI `--color-scale` 2026-12-08. Branch `op-t80-scale` (measured in Origin, graphing 27b and 27c): the menu's
placement at the page's top left corner, the **Color Scale Control** (Levels, Labels, Layout, Title, Line and Ticks),
and the default colour map's range for contour and colour-mapped plots. Open: the bubble scale's placement from the
menu and its properties, the pictures of the title's positions and of labels on the opposite side, the placement of the
legend's Add Color Scale, some range ends that are multiples of the quantum only in decimal (9 known cases, 27c), a Map link and scales for other plot kinds.
**Size:** M. **Spec:** [graphing](../spec/graphing.md) section 27 and 14.16. **Inventory:** Graph > New Color Scale (1); Graph legend: Add Color Scale, Add Bubble Scale (2).

## Goal

Enable the three greyed items. A colour scale (the bar hexbin and sunburst already draw) and a bubble scale
(Origin's size legend, measured in 14.16) become objects of the layer: added from the Graph menu or the legend's
context menu in one undo step, drawn in every export, selectable and deletable, saved in `.argos`.

## Origin facts

Only the bubble size legend is measured (graphing 14.16). The rest is from Origin's help (colorscale, bubblescale
pages, [W]); defaults, placement and enabling rules are undocumented, so Argos's choices are marked unmeasured in
graphing 27.

## Where

- Model: `crates/core/src/layer_scale.rs`, `Layer::scales` (serde default, skipped while empty).
- Drawing: `crates/plot/src/layer_scale.rs` (reuses `hexbin::draw_color_bar`, `sunburst::scale_ticks`,
  `plots::z_range`), `ObjectKind::Scale`, room in `layout::label_edges`.
- App: `Cmd::NewColorScale` with `MenuContext::can_color_scale`, `menus::graph_legend_menu(layer, can_color,
  can_bubble)`, `GraphOp::AddScale` / `DeleteScale`, scale context menu, selection JSON.
- Title editor: `dialogs/scale_title.rs`, `Action::EditScaleTitle`, `Cmd::EditScaleTitle`, and
  `app/ui_tests/color_scale.rs` (both scale kinds, undo/redo, project roundtrip/SVG export,
  cancellation, unchanged OK, and invalidation after deletion, Undo or project replacement).
- `.opj`: the writer warns and leaves them out (ADR 0008).

## Don't

Add Legend Title, New Table, Function Graph, display range/markers, Copy/Paste Format (T72), New Bubble Scale.

## CLI colour-scale request (2026-12-08)

`argos plot ... --color-scale` ensures an existing layer colour-scale object on every eligible
layer: the first visible symbol plot with a colour mapping supplies its data. It works with new
colour-mapped templates and `--graph` for an existing project. Existing colour-scale titles,
positions and bubble scales are retained; repeated requests are idempotent. Layers without an
eligible plot are skipped, and no eligible layer is an error before files are written. The shared
operation leaves the project unchanged on failure, including a later styling error.

Without the flag, template defaults are unchanged. `--no-legend` is independent of scales.
MCP's plot `options.color_scale` reaches the same shared request through the CLI bridge.
These are Argos request semantics, not measured Origin CLI parity. The scale renderer, mapping
rules, project schema and native writer limitations remain as above; no bubble-scale flag was added.

Implementation: `ops::args::PlotArgs`, `ops::cli_plot::plot_spec`, `ops::plot::PlotSpec` and
the private `ops::plot::color_scale` helper. CLI regressions cover opt-in defaults, saved/rendered
mapped-column values, preserving existing objects across mixed layers, repeat requests and
unsupported plots without output. Shared-operation tests cover rollback and serde defaults.
