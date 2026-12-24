# T106: Import Filters Manager

**Status:** Done. The Filter Manager has listed file types and saved import settings with Delete since
2026-11-16; per-filter drag-and-drop switches and exclusions with Apply and Cancel since 2026-11-30;
Customize Menu... (also File > Import > Add/Remove File Types...) and Edit since 2026-12-24.
**Size:** S. **Source:** greyed inventory package B13 (Tools > Import Filters Manager...).
**Spec:** `docs/spec/import-ascii.md`, "Dialog themes" and "Import Filters Manager".

## Goal

Tools > Import Filters Manager... lists the saved import settings, as Origin 2016's manager lists its
import filters; in Argos these are the import Dialog Themes of each importer (ASCII, CHI, Excel), which the
manager shows by kind and lets the user delete. The file-type switches and exclusions apply to drops.

## Origin facts

Measure in Origin 2016: the manager window (columns of the filter list, grouping, buttons).

## Done when

The item is enabled and lists and deletes saved import themes. Apply persists the drop rules across
sessions, and Cancel discards edits since the last Apply. Fmt, strict Clippy, tests and inventory pass.
