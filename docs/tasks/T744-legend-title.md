# T744: Add Legend Title (B3 slice)

**Status:** done 2026-12-22, **not measured**. Graph > Legend > Add Legend Title..., also in the Legend
submenu of the legend's right-click menu, opens the legend's text editor with a title line on top,
selected, so typing replaces it. Nothing changes until OK or Apply.
**Size:** S. **Source:** greyed inventory package B3 (Graph menu and graph legend menu).
**Spec:** `docs/spec/graphing.md` ("Legend title").

## What is known about Origin

- The entry is not in the legend menu of Origin 2016 (T70), and no public description of it was found.
- On the OriginLab forum ([Legend title](https://my.originlab.com/forum/topic.asp?TOPIC_ID=47919), 2023)
  a user who wants a legend title is told to put a line above the entries of the legend text.
- So the title is that line here, in Origin's own legend notation. The editor, the proposed text and the
  handling of a legend that has a title are Sheaf's design.

## Decided here (Sheaf's choices)

- A title is the first line when it has text and refers to no plot. `50 %(v/v)` is not such a reference.
  A second use selects that line instead of adding another one. An empty first line becomes the title.
- OK or Apply stores that the first line is a title (`Legend::title_row`). Only then does it stand above all
  columns. A first line typed in another way stays an entry, for example a heading over each column, so
  existing files draw as before.
- With the layer's legend hidden, OK shows it. For a right Y layer the title goes to the legend that lists
  its plots, not to a second legend, also when every layer's legend lists all layers. The entry is grey for a
  layer without listed plots, when the layer with the legend is hidden, and for a parallel plot (its
  legend lists groups and has no text).
- The label has "..." because the entry opens a window, as Edit Legend Text... does.
- A title makes automatic legend text custom, as every edit does: plots added or removed later need Update
  Legend, which keeps the title. Reconstruct Legend goes back to the automatic text without a title.

## Found and repaired on the way

- In a legend with several columns the title took an entry's place. It now stands above all columns.
- A first repair took every such first line for a title, which moved headings over columns in existing
  files. The stored flag replaces that.
- The editor started from plot order for stacked columns, floating columns and horizontal bars, whose
  automatic legend is drawn last plot first, so any edit turned the entries round. It starts from the drawn order.
- Update Legend dropped lines such as `50 %(v/v)` and `\l(1,s:5) own text`: it took them for references
  to plots that are gone.

## Convert to Standard Font Size: not to be built

This was the other B3 item of the Graph menu. In Origin it converts the font sizes of graphs from old
versions only. OriginLab's [FAQ-452](https://www.originlab.com/doc/Quick-Help/font_size_does_not_match_font_text)
says it is available only for graphs created before 8.5.1 SR0 and opened later, and that newer graphs have
the standard size already. Staff say the same on the forum: grey means that the graph is already converted.
Graphs made in Sheaf would keep it grey for ever. Whether an .opj file of such an old version needs the
conversion when Sheaf imports it was not looked at. (FAQ and forum were read as search extracts on
2026-12-22; the pages could not be opened from here.)

## Left

- Nothing is measured against an Origin version that has the entry.
- A first line that names a plot without its sample, such as `%(1,@LC)`, counts as an entry, not as a
  title: a title is then proposed above it.
- With Text Color Follows Plot on, the title takes the first plot's colour, as every legend line without a
  sample does.
- Plot Details > Legend still shows the automatic text of stacked columns and bars in plot order, so an edit
  there turns the entries round.
- Update Legend and Reconstruct Legend of the Graph menu act on the active layer's own legend, not on the
  legend that lists its plots (a right Y layer).
- Update Legend adds new plots at the end, also in legends drawn last plot first.
- The entry stays live when the only visible plots use columns without numbers, though their legend is empty.
- Edit Legend Text... on a right Y layer still opens that layer's own hidden legend.
- A legend written to .opj has no column count (known), so there a title over columns is one list.
