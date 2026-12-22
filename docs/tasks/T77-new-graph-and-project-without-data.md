# T77: New Graph, Save Project without Data, Duplicate Project without Data (B12, slice 1)

**Status:** done 2026-11-16 (branch `new-graph-nodata`; graphing.md 25, project-file-format.md "Projects without data").
**Size:** M. **Inventory:** File > New > Graph, Standard > New Graph, File > Save Project without Data...,
File > Duplicate Project without Data (4).

## Goal

Four greyed items work. New Graph (menu and button) adds an empty graph from the default template.
The two project items make a copy of the project with every cell value taken out.

## Origin facts (from Origin's documentation, NOT measured; Origin 2016 is only on Windows)

- New Graph, menu and Standard button, opens an empty graph window built from the default graph
  template (`ORIGIN.OTPU`), named Graph1, Graph2, ... (docs.originlab.com/origin-help/standard-toolbar,
  .../create-childwindow). No shortcut.
- Origin 2016 does not document the two "without Data" items. The nearest documented feature is
  File > Clone Project of the X-Function `clrAllData` (Origin 2020), whose mode 0 clears all data and
  keeps windows and operations; it asks to save a changed project first and opens the clone as
  UNTITLED. The "Exclude imported data when saving project" workbook option is a different feature.
- To measure on Windows: what an empty New Graph looks like (axis ranges), whether Duplicate shows a
  dialog, what it clears (masks, notes, formulas, matrices) and whether the copy becomes the open project.

## Built

- core `without_data.rs`: `Project::without_data()` (values, masks, notes, cell and conditional formats,
  filters, analysis marks and links, comparison sources removed; windows, names, labels, units,
  designations, formulas and all graphs kept; the original is not touched).
- app `app/no_data.rs`: `new_graph` (one undo step "New graph", focused), `save_project_without_data[_to]`
  (chooser, writes a copy; the open project, its file name and saved state stay), and
  `duplicate_project_without_data` (asks about unsaved changes like New Project; the copy replaces the
  project as an unsaved UNTITLED project).
- Menu items, toolbar button, `Cmd`/`Action` entries; tests in core, io (`.argos` and `.opj` round trip),
  plot (empty graph renders) and app (`ui_tests/new_graph.rs`).

## Don't

B6's sheet-tab Duplicate Without Data, Re-Import, Worksheet as Image, View Windows, folders, sample projects.

## Matrix cells in data-free copies (2026-12-08, codex:apple)

The copy helper previously cleared only workbooks, leaving matrix numeric cells in Save/Duplicate
Project without Data. It now replaces every matrix sheet's cells with the existing missing-value
representation while retaining dimensions, coordinate maps, labels, IDs, names and active sheet.
The source matrix buffers are unchanged; matrix-only and already blank projects are supported.
This is a correction to Argos's explicit all-values clearing policy, not a fresh Origin measurement.
The original Native2016 questions remain open. New Graph, menus, model and IO rules are unchanged.

Four Core regressions cover mixed/matrix-only copies, source-buffer independence and blank-matrix
shape/identity/idempotence. The clean baseline has two expected failures and two passing controls
on unchanged production. A new App regression saves/reloads `.argos` and `.opj` matrix copies, checks
source/undo/dirty/path/SVG preservation, then checks the unsaved Duplicate result. The `.opj` reopen
uses the existing companion-aware loader; the normal `.opj.argos` companion is retained.
Fmt, strict Core/App all-target Clippy, all 1,178 Core tests (one existing skip), all seven no-data
App cases, inventory and scope/history checks pass with source hashes fixed. The new UI case passes
on its first run. Independent inspection of the fresh `.argos` ZIP confirms both raw matrix payloads
contain only missing values (ten cells). The full workspace gate is pending; Native parity remains open.

## Combined scoped integration (codex:gmail, 2026-12-08)

The exact c0fea709 correction is present on combined source 316b07c7. Formatting,
strict Core/App all-target Clippy, all 1,186 Core tests (one existing skip), all
27 selected App editor/no-data cases, inventory and whitespace checks pass with
all crate hashes frozen. The actual new UI case saves and reopens both formats,
retains the finite source, dirty/path/undo state and source SVG, and duplicates
an unsaved data-free project. Independent inspection of the fresh `.argos` and
`.opj.argos` ZIP members confirms two correctly sized matrix sheets and ten NaN
cells in each archive. The runtime remains identical to the accepted four-path
pin; there is no IO/model change or new native parity claim. Full-workspace and
local-main integration remain pending.
