# T220: Dependents in Window Properties (parity "Dependents and linked results")

**Status:** done 2026-11-20 (Claude Windows "claude:1"), **not measured**. Window > Properties lists a
workbook's dependents (graphs, formula references, analysis results, cell links) and a graph's source
workbooks.
**Size:** S. **Source:** feature-parity "Dependents and linked results" (Window Properties > Dependents).
**Spec:** `docs/spec/ui-command-map.md` (Window Properties).

## Left

- Measure Origin's Dependents list (layout, what it includes); jumping to a listed window.

## Auxiliary data bookkeeping (2026-12-08, codex:apple)

Corrected the shared graph reference list to include horizontal errors, base, symbol size/colour,
parallel colour, treemap categories/order, sunburst categories and all slicer columns. A workbook
used only for those sources now appears in the existing graph's "Plots data of" list and lists
that graph under "Dependents". Lists still use project order and short names; equal values in an
unreferenced workbook create no link. Previous reference entries/order (including existing shared-X
duplicates) stay intact; newly found auxiliary IDs are appended once. No new model fields or
Window Properties controls, rendering or filtering changes were introduced.

Four Core regressions cover source roles, slicers, duplicate references and legacy ordering; a UI
regression checks the actual read-only labels and unchanged complete project/undo history/SVG after
Cancel, with an unrelated-workbook negative control. Fmt, strict Core/App all-target Clippy, all 1,174
Core tests (one existing skip), the new UI test and inventory/whitespace checks pass. Source hashes
stayed fixed throughout the accepted scoped run; the full workspace gate is pending. No fresh Origin
measurement or list-layout/navigation parity is claimed; the original Left items remain open.
