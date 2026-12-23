# Greyed items: what Argos does not have yet

Every Origin menu item Argos lacks is drawn greyed with the tooltip "Not available in Argos yet"
(`NOT_YET`; `grey`/`greys`/`grey_sub` in `crates/app/src/menus.rs`, `g(...)` in
`crates/app/src/toolbar.rs`, and `crates/app/src/panels/explorer.rs`). This file lists every one of
them, by menu, and tags each line with the package that will enable it. The packages and their order
are in [PLAN.md](PLAN.md).

Convert to Standard Font Size stays grey (`N`): Origin offers it only for graphs made before 8.5.1 SR0, see
[T751](T751-legend-title.md).

Listed at commit `23ac847` (2026-11-15, `main` after T55) in the paused cloud session;
recounted against its package tags during recovery.
Formatting and layer gaps were checked in source during recovery; other labels retain the
original inventory baseline. This is not a new runtime audit. **47 greyed items: 42 in the menu bar, 0 on the toolbars, 5 in context menus.** (On 2026-12-01 the 11 items that depend on OriginLab's websites or help were taken out of the menus, and Help > Check for Updates... now updates Argos through the installer.)

## How to read and keep this file

- A line is `` - `PACKAGE` Group: item · item [windows] ``. The tag in backticks is the package: a
  brief (`T58`), a backlog package of PLAN.md (`B4`), or `N` (not planned).
- A tag in square brackets at the end names the windows where the item is greyed when it is not on
  every menu bar: [Workbook], [Graph], [no window].
- Items greyed only because of the current state are left out (the current plot type under Change
  Plot to, Hide Other Layers with one layer, Go to Book with no workbook, "(none)" recent lists).
- **When you enable an item, delete it from its line here in the same commit** (delete the line when
  it is empty), then run `python3 tools/greyed-count.py --write`. It refreshes this table, the wave tables and
  the handoff totals. Use `--check` to detect stale counts before merging.
- When you grey a new item (a new Origin menu entry copied without its feature), add it here with a
  package tag.
- To check the list against the code, grep the helpers named above; the list is not generated.

## Count by package

Generated from the tagged lines below by `python3 tools/greyed-count.py --write`:

<!-- greyed-count:packages:start -->
| Package | Items |
|---|---|
| `T56` | 0 |
| `T57` | 0 |
| `T58` | 0 |
| `T59` | 0 |
| `T60` | 0 |
| `T61` | 0 |
| `T62` | 0 |
| `T63` | 0 |
| `T65` | 0 |
| `T66` | 0 |
| `T67` | 0 |
| `T69` | 0 |
| `T70` | 0 |
| `T71` | 0 |
| `T72` | 1 |
| `T73` | 0 |
| `T75` | 0 |
| `T76` | 0 |
| `T78` | 0 |
| `T79` | 0 |
| `T80` | 0 |
| `T81` | 0 |
| `T82` | 0 |
| `T83` | 0 |
| `T91` | 0 |
| `T96` | 0 |
| `T114` | 0 |
| `T120` | 0 |
| `T121` | 0 |
| `T122` | 0 |
| `T123` | 0 |
| `T124` | 0 |
| `T125` | 0 |
| `T126` | 0 |
| `T127` | 0 |
| `T128` | 0 |
| `B2` | 1 |
| `B3` | 0 |
| `B4` | 0 |
| `B5` | 3 |
| `B6` | 7 |
| `B7` | 0 |
| `B8` | 0 |
| `B9` | 1 |
| `B11` | 0 |
| `B12` | 0 |
| `B13` | 2 |
| `B14` | 6 |
| `B15` | 1 |
| `B16` | 15 |
| `N` | 10 |
<!-- greyed-count:packages:end -->

Briefs (`T`) hold 1 items, backlog packages (`B`) 36, not planned (`N`) 10.

Counts are **locations**, not unique capabilities: the same command in a toolbar and a context
menu counts twice; window qualifiers on one line do not multiply it. Retag items when ownership
changes. The baseline labels remain open until implementation or a documented reassignment.

## Menu bar

### File
- `B14` New: Image · Excel
- `B14` Open Excel...
- `N` Add Word Bookmarks to Analysis Template... [Workbook]

### Edit
- `B5` Paste Special [Workbook, Graph]
- `B5` Paste Link [Graph]
- `B5` Select... [Workbook]
- `B16` Button Edit Mode [Workbook, Graph]
- `N` Insert New Object · Links · Update Client [Graph]

### View
- `N` Menu
- `B16` Command Window · Code Builder
- `N` Quick Help · Smart Hint Log
- `B6` Actively Update Plots [Workbook]

### Plot

### Column

### Worksheet
- `B14` Convert to Matrix: Extract
- `B16` Worksheet Script...

### Analysis
- `B14` Mathematics: Special Filter...

### Image

### Graph
- `N` Fit Layer to Graph
- `N` Convert to Standard Font Size

### Data

### Gadgets
- `B9` Go To... (no documentation found, may not be in Origin's menu: T757)

### Tools
- `B13` System Variables...
- `B15` 3D OpenGL Settings...
- `B13` Protection: Protect Project...
- `B14` Virtual Matrix Manager...
- `B16` Package Manager... · Custom Menu Organizer... · X-Function Builder... · X-Function Script Samples...
- `B16` R Console... · Rserve Console... · Python Console...

### Format
- `N` Menu
- `B16` Programming Control...
- `B2` Object Properties... [Workbook]
- `B6` Snap to Grid · Merge cells [Workbook]

### Window
- `B6` Split [Workbook]
- `B16` Command Window · Script Window

## Toolbars


## Context menus

- `B6` Worksheet data cell: Insert Variables...
- `B6` Worksheet corner: Parameters · Filter
- `B16` Graph legend: Programming Control...
- `T72` Graph page > Paste Format To: All (needs a measurement in Origin, graphing 26.21)

No greyed item was found in the label-cell menu or the Integrate gadget menu.
