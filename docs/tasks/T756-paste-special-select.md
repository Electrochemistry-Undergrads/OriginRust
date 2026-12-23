# T756: Edit > Select... and a graph's Paste Link (B5 slice)

**Status:** done 2026-12-22, from Origin's documentation, **not measured**. A workbook's Edit > Select... finds
columns by one of their labels or by a pattern of columns to take and skip, and selects or hides them. A graph's
Edit > Paste Link and Paste Link Transpose put the copied worksheet cells on the graph as a text or a table that
follows the cells; the Text window's Paste Link puts one cell into a label.
**Size:** M. **Source:** greyed inventory package B5 (Select..., Paste Special, Paste Link of the graph).
**Spec:** `docs/spec/workbook-model.md` 13e-1 (Select...); `docs/spec/graphing.md` 17.11b (Paste Link).
**Argos's choices:** listed at the end of both sections.

## Paste Special stays grey

Origin has Paste Special in the worksheet's Edit menu: the owner saw the item there on 2026-12-23. What its window
offers was not seen and is not known, so Argos's item stays grey. OriginLab's documentation describes Paste Special
only as a command of other programs (Word, PowerPoint), where it offers an Origin graph as an OLE object or as a
picture (searches of originlab.com on 2026-12-22, read through the search engine's extracts). The variants a
worksheet could want are separate items in Origin and mostly in Argos too: Paste Transpose, Paste Link, Paste Link
Transpose and Copy's variants. To be filled in once the window has been opened in Origin itself.

## Links that showed another cell (2026-12-23)

A review found cases where a link showed a wrong value without a sign: deleted and re-created columns, sheets and
books, sorted or filtered rows, calculated columns and mirrors, names the notation cannot spell, moved sheets, names
that differ only in letter case, appended projects. The links are no longer changed by each command: after every
edit the document looks up which cell each link meant before it and writes the link again when needed
(`Project::follow_label_links`, `row_moves.rs`). Reports in Notes windows got a text cell's text and the link's
format too (T439). The worksheet links of T211 had the same fault and are fixed in the same way.

**Alt letters:** Select... has E. A workbook's Edit menu has one live entry more than its texts have letters to share,
so Replace..., which has Ctrl+H, has none; every other entry keeps the letter it had before.

**Ids after an undo:** a new column took the id of one that an undo had removed, so that the cells last copied, and
with them Paste Link, could mean the new column. Ids that were given out are now not given again after an undo.

## Left

- Paste Special (above).
- Select...: By LabTalk Script. The same window as Column > Select Columns, which newer versions list.
- Paste Link of a copied graph page as a linked graph object.
- Links in axis titles and legends; a plain Paste of worksheet cells into a graph.
- The substitution setting of a label in `.opj`.
- A comparison with Origin itself: the menu entries' windows, and which notation and format Paste Link writes.

## Found on the way, not part of this task

- Graphs, sparklines, pictures and arrows in cells do not move with inserted, deleted or sorted rows (read in the
  code, not tried in the window).
