# T826: Excel files with cell formats

**Status:** done 2026-12-25, **not measured** in Origin (only that `cellfmts` exists, is 1 by default and
does not change the values). An `.xlsx` or `.xlsm` import brings fonts, fill colours, alignment, wrap
text, simple number formats, column widths and row heights (Import Cell Formats, on by default;
`--no-cell-formats`; kept in import themes); the Excel export writes row heights and column widths.
**Size:** M. **Source:** Origin's Excel import setting `cellfmts`.
**Spec:** `docs/spec/import-excel.md` 7b (and 8, 9, 11).

**Documented by OriginLab** (originlab.com search summaries; the pages could not be opened from the build
machine): the `impExcel` / `impMSExcel` X-Functions and the Excel connector have Import Cell Formats;
`impMSExcel` names text colour, font and cell height; the two X-Function pages give different defaults.
**Measured** (spec section 2): `cellfmts` listed with default 1; `cellfmts:=0` gives the same values.
**Argos's choice:** everything about which formats are read and how they map (spec 7b), the handling of
Re-Import, the import modes and damaged files.

**Import time** (measured on the build machine, shared and busy; dev profile: workspace crates
opt-level 1, dependencies 3): 100 000 rows by 10 columns, every cell styled with one of three styles,
read in 1.03 and 1.05 s without formats and 1.59, 1.68 and 1.76 s with them (3 records). A third run
without formats took 2.0 s and is taken as load from other work.

**Left:**
- Measure in Origin which formats it takes over (fills, alignment, widths, header rows).
- Borders, percent and currency formats, rich text inside a cell, conditional formats, table styles.
- The Format Cells window has no strikeout or vertical alignment; an imported one can only be cleared.
- A width or height that came from the file does not follow a later change of it on Re-Import.
- Long Name, Units and Comments cells are drawn on one line: an imported Wrap Text or vertical alignment is
  kept there but not shown.
- MCP's `import_files` has no switch for Import Cell Formats (it reads the formats).
- Sort Columns (each column on its own) of a wide striped import is slow: 20,000 rows by 50 columns take 23 s
  against 0.1 s without formats. The usual sheet sort is quick.
- A styles part in which one style names a missing font or fill loses the formats of all cells, with a warning;
  only that style should fall back.
- A file whose zip entries are written with backslashes gives its values but no formats, with a warning.
