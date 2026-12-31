# T823: The grey entries of the layout page's menus

**Status:** done 2026-12-25. What the entries do was **not measured**: it follows OriginLab's help where that says
something, and is Argos's choice elsewhere. Their names, places and keys were measured on 2026-12-23 (T237).
**Size:** M. **Source:** greyed inventory package B14 (Layout page, menu Layout).
**Spec:** `docs/spec/layout-page.md`, "Menus" and "Copy Page, pictures, Paste and tables".

## Done

- Copy Page [Ctrl+J], and Ctrl+C with nothing selected: the page as a picture, 40 % size, 300 dpi.
- Insert Images From Files...: PNG, JPEG, GIF and BMP as a new kind of layout item, the file's own bytes in the
  project, drawn on screen, in print and in every export. Several files at once (2026-12-31): one undo step,
  stepped from the clicked point, turning back at the page's edge and keeping off the corners already taken
  (review fixes 2026-12-31); a file that cannot be read is named in one message, the others are inserted.
  The graph page and the data cell use the same file filter and reading (`argos_io::image_import::read_files`).
- Paste [Ctrl+V]: a text, copied cells as a table, a picture, or an object copied on a layout page (Ctrl+C and
  Ctrl+X on the selected object).
- Paste Link [Ctrl+Alt+V] and Paste Link Transpose: a copied graph page as a live picture; copied worksheet cells
  as a text or a table that follows them.
- New Table...: tables on layout pages, edited cell by cell with a double-click.
- Set and Clear Picture Holder: a frame in place of a graph, worksheet or picture on the screen only.
- Tests: `layout_page::tests`, `label_links::tests` (core); `image_import::tests`, `project_file::tests`,
  `feature_tests` of the `.opj` writer (io); `layout_render::tests` (plot); `layout_clip::tests`,
  `ui_tests::layout_paste` and `ui_tests::notes_window` (app).

## Stays grey

- Insert OLE Object, Copy Format, Save Format as Theme..., Print View, Global Speed Control; the reasons are in
  the spec.

## Left

- Measure in Origin: the size and place of an inserted or pasted picture, what Paste makes of a copied graph page,
  the letters of a table, Ctrl+C with an object selected.
- SVG and TIF files, linked files (Origin links files over 800 KB by default), an Object
  Properties window for pictures.
- Reading pictures from the real clipboard was compiled for Linux only; it was not tried on Windows or macOS.
- A picture pasted again and again after a click near the diagonal to the lower right corner ((0.93, 0.93) of the page)
  can land exactly on an older copy after five or more pastes: both steps turn back at once (`put_on_page` in
  `crates/app/src/app/layout_paste.rs`).
- A very long table or text widened to a large part of the page is refused as too large by the picture formats at
  300 dpi; PDF and SVG work. `render_layout_item` should draw only what lies on the page.
