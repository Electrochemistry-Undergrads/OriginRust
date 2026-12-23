# T756: Edit > Select... and a graph's Paste Link (B5 slice)

**Status:** done 2026-12-22, from Origin's documentation, **not measured**. A workbook's Edit > Select... finds
columns by one of their labels or by a pattern of columns to take and skip, and selects or hides them. A graph's
Edit > Paste Link and Paste Link Transpose put the copied worksheet cells on the graph as a text or a table that
follows the cells; the Text window's Paste Link puts one cell into a label.
**Size:** M. **Source:** greyed inventory package B5 (Select..., Paste Special, Paste Link of the graph).
**Spec:** `docs/spec/workbook-model.md` 13e-1 (Select...); `docs/spec/graphing.md` 17.11b (Paste Link).
**Argos's choices:** listed at the end of both sections.

## Paste Special stays grey

OriginLab's documentation describes Paste Special only as a command of other programs (Word, PowerPoint), where it
offers an Origin graph as an OLE object or as a picture. Nothing was found on what the item in Origin's own
workbook or graph Edit menu does (several searches of originlab.com on 2026-12-22; the pages themselves could not be
opened, only the search engine's extracts). That it is the Windows window for an OLE or other clipboard format is a guess. The
variants a worksheet could want are separate items in Origin and mostly in Argos too: Paste Transpose,
Paste Link, Paste Link Transpose and Copy's variants. To be filled in once the item has been opened in Origin itself.

## Left

- Paste Special (above).
- Select...: By LabTalk Script. The same window as Column > Select Columns, which newer versions list.
- Paste Link of a copied graph page as a linked graph object.
- Links in axis titles and legends; a plain Paste of worksheet cells into a graph.
- The substitution setting of a label in `.opj`.
- A comparison with Origin itself: the menu entries' windows, and which notation and format Paste Link writes.

## Found on the way, not part of this task

- Cells linked in a worksheet (T211) do not follow inserted or deleted rows: neither the linked cell's own row nor
  its source row moves (`Worksheet::cell_links` is not touched by `insert_rows` and `delete_rows`; read in the code,
  not tried in the window). This was so before T756. Links in a graph's text do follow. A fix has to settle what a
  link to a deleted cell becomes, and what sorting and Insert Cells do to links.
