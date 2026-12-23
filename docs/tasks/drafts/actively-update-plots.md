# Brief: View > Actively Update Plots [Workbook]

> Draft of 2026-12-23 for **T816**, claimed by `claude/relaxed-shannon-2v6slz`. Written from the code at f922e686 and Origin's public
> documentation; nothing was measured in Origin and the draft had no full second review. Use or ignore it, and
> delete this file when the task's own brief exists.

Verdict: **build** (a small slice with one hard rule). Size M. Independent of the other two briefs; touches
graph_view.rs and only one literal in grid.rs. Line numbers are of f922e686; T756 moves them, names are
authoritative. Start after T756 and T747 (legend) are merged.

## The rule that must hold

Data, axes, results, exports, prints, copies and saved files are always current. Off only means: the **picture in a
graph window that is not active** may wait. Such a picture always says so on itself. A held picture without the
note, or a held picture outside a graph window, is a bug.

## What the user sees

- View > Actively Update Plots in a workbook window: a tick, on by default. One undo step, saved with the project.
- On: as today.
- The item is in the workbook's View menu only, as documented; there is no shortcut.
- Off: when values change that a graph window shows, and that window is not the active one, it keeps its picture. A
  yellow strip at the top of the window says: "The data has changed since this was drawn. Click to update."
- It is drawn again at once when the graph is activated in any way (click, Window menu, explorer, Ctrl+Tab), on F5
  (Window > Refresh, for all graphs), when the tick is set again, or when anything else about the graph changes.
- Turning it off says in the status bar: "Graph windows wait until they are activated or F5 is pressed. Exports and
  prints always use the current data."

## Evidence

Documented by OriginLab (web search extracts, 2026-12-23, checked again in review; pages not fetchable here):
- FAQ-700, https://docs.originlab.com/quick-help/turn-off-update-plot/ : by default a changed value in a worksheet or
  matrix updates its plot without the graph window being activated again; unticking View: Actively Update Plots
  turns this off; the saved project keeps the setting.
- Release notes 2015, https://www.originlab.com/doc/ReleaseNotes/Other-Graphing-Improvements-in-2015 (ORG-5705): ticked
  by default since 9.2; the change made floating graphs follow the worksheet at once.
- Forum, OriginLab staff, https://my.originlab.com/forum/topic.asp?TOPIC_ID=18116 : the item is there only with a
  worksheet active. F5 refreshes a graph window (https://docs.originlab.com/origin-help/hotkey-in-origin/).
Seen in Origin 2016: the ticked item (gui-look.md:359).
Inferred, not measured: that a graph is redrawn when it is activated ("without ... activated again" implies it).
Argos's choices: the strip; that exports, prints, layout pages, graphs in cells, graph sheets and Notes pictures
always follow; label and axis changes at once; undo. Whether Origin exports a graph as last drawn is unknown;
Argos must not copy that even if it does.

## How graphs follow data now

- There is no push. Every change goes through `Document` (crates/core/src/history.rs): `edit_with_token` (:145)
  recalculates formulas, links, mirrors and analyses in the same step, then `revision += 1`. Undo, redo, `adjust_view`
  and `replace` also add one. This covers typing, imports, Auto Refresh (app.rs:5951), re-import, paste, the Data
  menu tools and the AI link (live.rs `step`).
- A graph window draws again when `GraphTexture::revision != doc.revision()` (graph_view.rs:894-898), so **every** edit
  redraws every shown graph window, also unrelated ones. Axis limits that follow the data are worked out while drawing.
- The same comparison is in layout_view.rs:104, notes_view.rs:36, grid.rs:1063 (graphs in cells), view_modes.rs:295
  (full screen), printing.rs, and the previews. Exports, print and Copy Page draw from `doc.project()` each time
  (app.rs:1467, :1565-1601, dialogs/export.rs:480). None of these change.

## Data model and file format

`Project` (crates/core/src/project.rs:105): `#[serde(default, skip_serializing_if = "std::ops::Not::not")]
pub plots_wait: bool` (true = the tick is off). Changed with `doc.apply("Actively Update Plots", ...)`, like the other
project switches.
- Old projects: missing = on. An older Argos ignores the key and updates at once, which is always safe.
- The picture and its state are never saved: an opened project draws all graphs new.
- `.opj`: where Origin stores it is not known, so the writer drops it with a warning (a companion keeps it), as it does
  for frozen panes. Reading `.opj`: on.
- `append_into` (:966): the open project's setting stays. `Project::new` (:528).

## Code

New module `crates/app/src/plot_hold.rs`, about 200 lines:

    pub struct Drawn { graph: Graph, master: Option<Graph>, inputs: Vec<Input> }  // what the picture was made from
    pub enum State { Current, Held, Redraw }
    pub fn drawn(project, graph) -> Drawn
    pub fn compare(project, graph, Option<&Drawn>) -> State    // no `Drawn`: Redraw
    pub fn mark(project, active, graphs: &mut HashMap<WindowId, GraphUi>)
    pub fn strip(ui, rect)                                     // the note; also its accessible label

`inputs`, each column and each sheet **once** (`referenced_columns` repeats a shared X):
- for each of `Graph::referenced_columns()` (core graph.rs:81) the column's `data`, `mask`, `mask_disabled` and
  `data_range`;
- for each sheet of these columns its `filter` (its `keep` list has one entry per row, so do not store it per column)
  and `view.ignore_hidden_rows`;
- for a layer whose `FieldSource` is `Matrix`, that `MatrixSheet` (it compares missing values as equal);
- after T756, for each label whose text contains `%(`, the text that `Project::resolve_label_links` gives. This needs
  no knowledge of the notation.
Column data is behind an `Arc` with a `ptr_eq` shortcut, so a copy costs nothing and only changed columns are compared.
A column or sheet that is no longer there: `Redraw`.

`compare`, in this order:
1. There is no `Drawn`, or the `Graph` itself, or the graph `Project::master_graph_for` gives, differs from the one
   drawn: `Redraw`. The master's own columns are not inputs, so a change of them falls under rule 3.
2. An input differs: `Held`.
3. Neither: `Redraw`. The revision moved for a reason this module does not know (a long name in the legend, the mask
   colour, a dependency someone adds later). Never assume the picture is still right. This makes a forgotten
   dependency cost time, not correctness, and undoing the edit clears the note.
While a picture is held, a further change that rule 1 does not see (mask colour, a long name) stays covered by the
same note until the redraw.

Hooks:
- `GraphUi` (graph_view.rs:210): `pub hold: bool`, `pub drawn: Option<Drawn>`, `pub redraw: bool`,
  `compared: Option<(u64, State)>` so that comparing happens once per revision.
- `graph_view::show` at `let stale` (:894): when only the revision differs, `state.hold`, no `redraw`, and `compare` says
  `Held`: do not render; paint page shadow, image, border, `paint_scroll_bars`, an existing `state.error` and the strip,
  then **return**: before the active-layer indicator, selection, read-out, hit tests, tools, reader, gadget, layer icons
  and menus. The scene is old, so nothing may be read from it or dragged on it. An open gadget is not closed; it is
  drawn again with the current data after activation.
  A new size, zoom or view mode also redraws, from the current data: one rule less and always the safe side.
- After a **successful** render (:913): `state.drawn = doc.project().plots_wait.then(|| plot_hold::drawn(..))`, from
  `doc.project()`, not from the stretched copy that Window and Draft View render; `redraw = false`. No copy when the
  tick is on. After a failed render keep `drawn` as it is: it belongs to the picture still shown.
- app.rs before `self.workspace.show` (:10973): `plot_hold::mark(...)`, given `self.workspace.active()`, sets `hold = plots_wait && active != id`, for window
  graphs only. The `GraphUi`s of graph sheets (`BookUi::graph_sheets`) are never marked.
- app.rs `refresh` (:7236): set `redraw` on all graphs first, also on its early returns.
- Menu: menus.rs:1553 becomes `item("Actively Update Plots", Cmd::ToggleActivePlots)`, tick in `show_entries`
  beside `page_breaks`, `MenuContext::active_plots` where the struct is written out: app.rs `menu_context`, grid.rs
  `book_ctx`, graph_view.rs `graph_context`, and the test `commands_say_what_is_missing_when_they_cannot_run` in
  menus.rs (true in the last three). `Action::ToggleActivePlots`, one line in app.rs `apply`.

Activation: the press is noticed after the windows were drawn (workspace.rs `show`), so on that frame the held window
returns early and on the next one it is current. A click or drag that starts on a held graph then acts on the new
scene. Test this, it is the one race.

## Interactions

| With | What happens |
|---|---|
| Typing, paste, fill, Set Values, sort, mask, filter | Held with the note |
| A filter's condition column edited (not applied again), a column's number or date format | Not known to be plain data: redrawn at once (rule 3) |
| Minimised or hidden graph window | Nothing is drawn; restoring it makes it active, so it is current |
| Recalculation, analysis results, cell links | Results are current in the sheets; a graph of them is held. If the run also changes the graph (a fit line added), it redraws |
| Import into the same columns, Auto Refresh, AI link | Held; this is the use for a fast source |
| Columns deleted or a plot added | The graph itself changes: redrawn |
| Undo / redo | Same comparison; back at the drawn values the note goes away |
| Moving a data point in a graph | That graph is active; other graphs of the column are held |
| Layout page, graphs in cells, graph sheets, Notes, full screen, previews | Current, always |
| Export, Send to PowerPoint, print, Copy Page, batch, CLI, `argos-mcp` | Current, always; also for a held window |
| Time Series Explorer playing in an inactive window | Changes the graph, so it redraws |
| Rescale and other graph commands | Need the active graph, so it is current |
| New project, opening a file | Drawn new; no `drawn` left (`graphs` is cleared) |

## Step order

Field, `.opj` warning, tests; plot_hold with unit tests; graph_view hook; menu; F5; docs (gui-look.md; ADR not needed).
Lead: remove `B6` Actively Update Plots from greyed-items.md, count, `feature-parity.md`.

## Tests (`ui_tests/plot_hold.rs` and unit tests in plot_hold.rs)

- On (default): an edit redraws the inactive graph; no `drawn` copy exists; the project file has no new key.
- Off: edit a plotted cell: texture unchanged, note shown; an unrelated cell: no note, redrawn.
- **Off: export PNG and SVG, Copy Page raster, print PDF of the held graph equal those of the same project with the tick
  on.** The most important test.
- Click on the held graph: current in the next frame, note gone, and a drag that began with that press moves an object of
  the new scene.
- F5 in the workbook, tick on again, legend text change, resize, mask colour change: redrawn.
- Held, then a mask colour change: still the note. An edit of an unrelated cell while held: still the note.
- A graph drawn while the tick was on, tick off with one step, then an edit: held, not blank.
- Window View and Draft View: held too, and unchanged data does not redraw every frame.
- Undo of the edit: note gone. Undo of the tick: on again.
- Recalculated column, filter change, matrix source, error-bar column, label link cell (T756): held.
- For every role in `auxiliary_plot_columns_make_dependency_links` (dependents.rs): held or redrawn, never old
  without the note.
- Layout page, cell graph and graph sheet of the same graph change while the window is held.
- Save, open: tick off, all graphs current. `.opj`: warning and companion. Old file: on.

## Left out

The item for matrix windows (documented only as a worksheet's), a per-graph setting, holding layout or cell graphs, skipping
redraws of unrelated graphs while the tick is on (a possible gain, not this feature). To measure: what Origin shows after
activation and F5, exports with the tick off, floating graphs and layout pages, whether the tick is per project or program.

## Corrections after review

- `compare` without a stored `Drawn` is now defined (redraw), also after a failed render and for the stretched copy of
  Window and Draft View.
- Inputs are stored once per column and sheet; the filter's row list would have been copied per plotted column.
- Label links (T756) are compared as resolved texts, which needs no list of cells.
- The early return is placed exactly, with what is still painted; what happens to an open gadget is stated.
- A master graph's own data is no input: redraw. A column that is gone: redraw.
- Named the four places that write out `MenuContext`; the menus.rs one is a test, not at the line given.
- The documented default, the saved setting and "worksheet only" were confirmed by search. That activation or F5
  redraws, and what Origin exports, stay inferred or unknown and are labelled so.
