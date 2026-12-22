# T747: Legend > Add Legend Title

**Status:** in progress 2026-12-22 (cloud session; claimed here because the board is not in the cloud).
**Size:** S. **Source:** greyed inventory package B3 (Graph > Legend, and the right-click menu of a legend).

## Goal

A title above the entries of a legend, as the menus of newer Origin versions offer. The item is not in Origin 2016's menu (T70).

## Origin facts

- [The forum answer of Origin's staff](https://my.originlab.com/forum/topic.asp?TOPIC_ID=47919): a title is a fixed text in the first line of the legend.
- [Graph legends](https://www.originlab.com/doc/origin-help/legend-colorscale): since Origin 2024 fixed text in front of the entries stays when the legend is
  reconstructed or updated.
- Not known: the text and the look of a new title in the newer versions.

## Where

`Legend` in `crates/core/src/graph.rs`, `draw_legend` in `crates/plot/src/layout.rs`, `GraphOp` in `crates/app/src/{actions,graph_view,menus}.rs`,
Plot Details > Legend, `crates/io/src/opj/write/graph.rs` (the first line of the text).

## Steps

1. A field for the title, so that an automatic legend stays automatic below it.
2. Drawing: the title in the legend's font above all columns.
3. The two menu items, a Title box in Plot Details > Legend, find in project, save as `.opj`.
4. Tests; graphing.md 6.3a; greyed-items.md and the sentence in HANDOFF.

## Done when

The title can be added, edited, removed and undone, stays on Reconstruct and Update, and is drawn and exported.

## Don't

Don't put the title into `Legend::text`: the automatic text would stop following the plots.

## Result

As planned. The new title reads "Legend Title"; compare that and its look with a newer Origin when one is at hand. Tests: `legend_title_tests.rs` (plot),
`ui_tests/legend_title.rs` (app), `graph_feature_tests.rs` (`.opj`).
