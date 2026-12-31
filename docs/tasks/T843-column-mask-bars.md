# T843: Column and Mask toolbars, also masking on a graph

**Status:** done 2026-12-27, not measured.

Size: M

## Goal

Two new toolbars with icons drawn by ourselves: **Column** (set as, move, swap, sparklines) and **Mask** (mask, unmask, colour, hide or show, swap, disable), also usable on a graph as in Origin.

## Origin facts (OriginLab's published help, nothing measured)

- [documented] user-guide/toolbars and origin-help/column-toolbar, the Column bar in this order: Set as X, Set as Y, Set as Z, Set as Y Error Bars, Set as Labels, Set as Disregard, Set as Grouping, Set as Subject,
  Move to First, Move Left, Move Right, Move to Last, Swap Columns, Add Sparkline. They act on the selected columns. Add New Columns is a button of the *Standard* bar: it stays there.
- [documented] origin-help/mask-toolbar, the Mask bar in this order: Mask Range, Unmask Range, Change Mask Color, Hide/Show Masked Points, Swap Mask, Disable/Enable Masking.
  Mask Range and Unmask Range act on the selected cells of a worksheet; "with a graph active", they start a tool to choose the points. Swap Mask and Hide/Show are described for graphs only.
- [documented] Buttons are dimmed when the object they act on is not active; View > Toolbars shows and hides bars.

**Argos's choices**
- Both bars stand at the bottom beside 2D Graphs (the page keeps its height). Shown at the start, hidden in View > Toolbars like the others.
- Argos has six Set as buttons on the Standard bar, where Origin has none: they **move** to the Column bar and keep their icons; the tips "Set as Y Error" and "Set as Label" become "Set as Y Error Bars" and "Set as Labels".
- On a graph Mask Range starts the tool of Data > Mask Data Points, Unmask Range starts it already switched to unmasking (what the key U does).
- Swap Mask: selected cells of a worksheet (as Column > Mask > Swap); on a graph the active data plot's Y column: every cell within the column's data swaps its mask (a cell without a value too, as the worksheet command does), one undo step "Swap mask".
- Hide/Show and Disable/Enable are drawn pressed while masked points are hidden / masking is disabled, and their tooltip changes ("Show Masked Points", "Enable Masking").

## What the code has

- `crates/app/src/toolbar.rs`: `Bar` (`ALL: [Bar; 7]`, `name`), `Icon`, `items` (a table made once for each bar: look how it stores them), `build(bar)`, helpers `b(icon, tip, cmd, menu)`, `gap()`; `draw_button` (the `on` match draws a button pressed; **an `on` button gets `Sense::hover`, so it cannot be clicked**), `accent`, `Pen` (16 by 16 box; `line`, `rect`, `fill_rect`, `circle`, `dot`, `text`, `arrow`), `Pen::icon`; tests at the end.
- `crates/app/src/app.rs` ~11655: panel `toolbar_2d_graphs`, `show_row(ui, &[Bar::Graphs2D], ...)`; ~3848 `Action::MaskColor`, `ToggleMasking`, `ToggleHideMasked`; ~4064 `Action::GraphTool`. Find them with grep; never open `app.rs` whole.
- `crates/app/src/menus.rs`: `Cmd::{SetAs, MoveColumns, SwapColumns, AddSparklines, Mask, MaskColor, ToggleMasking, ToggleHideMasked, DataTool}`, `resolve`, `MenuContext {book, graph, cells, selected, curve, ..}`; `column_menu` (menu bar: Set As, Mask) and `column_header_menu` (right-click: Move Columns, Swap Columns..., Add or Update Sparklines...). `set_masking_disabled(ctx)` and `set_masked_hidden(ctx)` hold the two states, read by private functions of the same names without `set_`.
- `crates/app/src/data_tools.rs`: `State.unmask`; `graph_view.rs` keeps it as the private field `data` and resets it when no tool is on.
- `crates/core/src/sheetops.rs`: `Worksheet::mask_cells(columns, rows, MaskOp)` already does Swap; it leaves out only rows below the column's data and returns the number of cells changed. `crates/core/src/graph_data.rs`: `Document::mask_points`, `Project::mask_data_cells`.

## Steps

1. **Core.** `Document::swap_plot_mask(column) -> Result<DataEditReport, DataEditError>` beside `mask_points`: finds the sheet and the column, calls `mask_cells(.., MaskOp::Swap)` over all rows, one undo step; nothing is recorded when no cell changes.
2. **Commands.** New `Cmd::MaskRange { unmask: bool }` and `Cmd::SwapMask`, for the bar only (no menu entry). `resolve`: a workbook gives the same action as `Cmd::Mask(Apply | Remove | Swap)`, with the same reason when nothing is selected; a graph gives a new `Action::MaskTool { graph, unmask }` and `Action::SwapPlotMask(column)` (column = `c.curve`'s, else "no data plot" reason); any other window: `NEED_BOOK`'s kind of reason.
   `Action::MaskTool` runs the code of `Action::GraphTool` with `GraphTool::Data(DataTool::Mask)`, then sets `unmask` in the graph's tool state, to false for Mask Range too, since the state outlives a change of tool (make a small method on the graph state). `MenuContext` needs a new field that tells the bar whether the tool is unmasking. A second click on the lit button ends the tool.
3. **Bars.** `Bar::Column`, `Bar::Mask` at the end of `Bar::ALL`; `build` for both with the tips above, gaps after Subject and after Move to Last; take the six buttons and one gap out of Standard. Menu names for `b`: X, Y, Z, Y Error, Label, Disregard, Group, Subject, To First, Left, Right, To Last, Swap Columns, Add or Update Sparklines; Mask bar: Change Color, Hide Masked Points, Disable Masking. In `app.rs` the bottom panel shows `[Graphs2D, Column, Mask]` when any of them is on.
4. **Pressed state.** Give `draw_button` a second notion, "pressed but can be clicked", for the mask tool and the two switches; the Pointer and tools behave as now.
5. **Icons**, our own drawing in the style of the present ones (two colours, 1.2 px lines). Never look at or trace Origin's. Suggestions:
   - Grouping, Subject: `Letter('G')`, `Letter('S')`.
   - Move: a column (narrow rectangle, accent fill) with an arrow left or right; First and Last have a bar at the arrow's end. Swap: two columns, an arrow each way above and below. Sparkline: a cell frame with a small zigzag.
   - Mask: a small grid with a filled accent block; Unmask: the same block as an outline; Color: the block with three dots; Hide/Show: an eye (two arcs and a dot); Swap: a block and an outline with an arrow between; Disable: the block with a line through it.
6. **Docs.** gui-look.md (new short section "Column and Mask toolbars": facts and choices), ui-command-map.md if it names the place of Set as, row "Toolbars" in feature-parity.md ("no Style, Layout or 3D bars"), task row and brief. No greyed item changes: check with `python3 tools/greyed-count.py`.

## Limits and refusals

- No column selected: the reason that the menu command gives. Swap Columns needs exactly two selected columns. All through `resolve`; no new texts except the ones above.
- A narrow window cuts the bars at the right, as it does with the Standard bar now.

## Tests

- `toolbar.rs`: `the_bars_hold_origins_buttons_in_origins_order` with both full lists. `every_button_with_a_command_...` walks only the menu bar: let it also walk `menus::column_header_menu()`, and name the bar-only commands in `is_tool`'s neighbour (their `menu` is empty). `ALL` has 9 bars; accents of neighbours still differ.
- `crates/app/src/app/ui_tests.rs`, `new_layout_is_live_and_enabled_toolbar_buttons_follow_the_selection`: "Set as X" is now on the Column bar; that one line changes its bar name, nothing else.
- New `crates/app/src/app/ui_tests/column_mask_bars.rs` (`mod` line as for the others):
  select a column, Set as Z, Move to First, undo both; two columns, Swap; no selection: greyed; mask selected cells, swap, unmask; colour changes;
  on a graph: Mask Range starts the tool and a drag masks points, Unmask Range and a drag unmasks them, Swap Mask masks exactly the unmasked points, one undo brings them back;
  Hide Masked Points is drawn pressed, a second click shows them again; hiding the bars in View > Toolbars removes their buttons.
- Core: `swap_plot_mask` with an already masked cell, a missing cell, an empty column, one undo step.
- Take a picture of the window (docs name the `--show` way) and look whether every icon can be told apart, also greyed.

## Don't

Do not change what the menu commands do, nor the other bars. No icons from files.

## Left out

(Remembering the hidden bars between sessions was left out at first; it is done now: `toolbars.json`, see gui-look.md.)

Style, Layout, Arrow and 3D bars; dragging bars to another place, the Customize window; the Data Selector (range markers) as the way to choose points; Swap Mask over all plots of a graph.
