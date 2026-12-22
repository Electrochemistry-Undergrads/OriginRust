# T12: More plot types

**Status:** items 1-5 and the pie of item 6 done (items 1-2 merged `d0dbb37`, 3-5 and the pie `179a21d`): stacked area, 100 % stacked area, fill area between two columns; histogram (Origin's automatic bins) and box chart; bubble and colour mapped symbols; flat pie. Colour lists of column and area templates measured and copied (spec 14.14: Column and Box start at red, stacked column and area templates use the theme list). Stacked bar, 100 % stacked bar and floating bar done (spec 14.12, merged 2026-11-13). Polar done (spec 14.18, merged 2026-11-13: layer-level `Coords`, templates `polar` and `polar-r-theta`, menu and toolbar). Radar (14.19; spokes, rings and symbols compared with Origin in T739), ternary (14.20; compared in T739, no difference found), 3D Color Pie and 2D B&W Pie (14.21; the "2D Color Pie" menu item is gone, `-t pie` stays) merged 2026-11-13, none measured against Origin. Left: polar/ternary axis dialogs, Smith chart, wind rose, Piper, exploded slices, a general pattern-fill model (hatches exist only for pies), grouped box charts and box data points (need T10's group columns), histogram hatch fill and distribution curve, drop lines (Origin's colour map of colour mapped symbols was measured and copied in T80/T737, graphing 27a; the bubble size legend in 14.16); 100 % labels and join lines; the `xy-error` golden was not looked at; none of the new types is written to `.opj` (the save warns). **Size:** L, one commit per type. **Branch:** `plot-types`. **Model:** Sonnet.
**Detail:** audit C "Missing plot types". **Spec:** `docs/spec/graphing.md` (plot types, section 2
styles), `docs/spec/feature-parity.md` (P0/P1 tags decide order).

## Today

`PlotKind` in `crates/core/src/graph.rs`: Line, Scatter, LineSymbol, Column, Area. Templates in
`crates/core/src/template.rs` (`enum Template`); drawing in `crates/plot/src/plots.rs`; menus in
`crates/app/src/menus.rs` (Plot menu `grey_sub` entries). Error bars: symmetric Y only.
Matrices, contour and heatmaps belong to session `originrust-3a`: do not start them.

## Order (owner's figures first)

1. Stacked column, 100 % stacked column, horizontal bars (Bar), floating column.
2. XY error bars: X error, direction (+/-/both), cap width (today fixed `half_cap = 0.6*size`).
3. Stacked area, fill area between two plots.
4. Histogram plot (bins exist in `crates/calc/src/freq.rs`) and box chart.
5. Bubble and colour-mapped symbols (size/colour from a column).
6. Pie; polar; ternary; radar (later).

Per type: add to PlotKind and Template, draw it, menu item live, CLI `argos plot -t <name>`, golden
image (`crates/plot/tests/golden`; see LESSONS on `ARGOS_UPDATE_GOLDEN`), `.opj` write or a save
warning. Compare the look with Origin via `tools/origin-ref/` export (`expGraph` with an explicit
folder: LESSONS "Origin writes to the owner's user folder...").

## Done when

Each type: drawn like Origin by eye on one probe, golden test, menu + CLI, `.opj` handling; checks pass.
