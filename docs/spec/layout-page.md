# Layout pages (T237)

A layout page is a window that arranges live pictures of the project's graphs, worksheets, text and
drawn objects on one page for print, as Origin's File > New > Layout does. Placement, the look of a
worksheet, the text defaults, the menus and the Layout Page window were measured from the running
Origin on 2026-12-23 (screenshots and dumps: `re-workspace/scratch/t237-layout/`, local). Sections
without "measured" are Argos's choice.

## Model (`crates/core/src/layout_page.rs`)

- `Window::Layout(LayoutPage)`: an id, a short name (`Layout1`, `Layout2`, ...), a long name, the
  page size in points (768 x 576, 10.667 x 8 in, by default: Origin 2016's new layout page reports
  `page.width` 6400 and `page.height` 4800 at 600 dpi, measured 2026-11-21, T274; its graph page is a
  different 6432 x 4923), and items. One page unit is 1/600 in = 0.12 pt.
- An item (`LayoutItem`) is a rectangle in fractions of the page (0,0 at the top left) with its
  content. Slice 1 has one kind, `LayoutContent::Graph { graph }`: a live picture of a graph
  window that follows the graph's changes.
- Renaming, duplicating and appending projects work as for other windows. Appending renumbers the
  graphs an item names. The page is saved in `.argos` files (inside `project.json`); `.opj` leaves it
  out with a warning.

## App

- File > New > Layout and the Standard toolbar's New Layout make an empty page as one undo step
  ("New layout"). The new page becomes the active window.
- A layout window has its own menu bar: File, View, Layout, Tools, Window, Help.
- Layout > Add Graph... lists the project's graphs. OK closes the list; the next click or drag on
  the page places the graph ("Add graph to layout", one undo step). Esc cancels; a click off the
  page does nothing.
- The window draws the page on a grey ground, scaled to fit, with each graph rendered by
  `argos-plot` at the size it takes on screen. A deleted graph leaves an outlined empty box.

## Where an added object lands (measured)

Origin asks for a click or a drag on the page after Graph Browser / Sheet Browser (Text tool: a
click). In page units (600 dpi):

| object | click | drag |
|---|---|---|
| graph | 1000 wide, height 1000 x graph page height / width, centred on the click | top left corner where the button went down, width = the drag's width, height from the graph page's shape; the drag's height is ignored |
| worksheet | 1000 x 1000, centred on the click | the dragged rectangle |
| text | left end at the click, first line centred on it | (not measured) |

- The graph size does not depend on the layout page's size (6400 x 4800, 12800 x 4800, 4800 x 6400,
  3200 x 2400, 20000 x 15000, 12800 x 9600 tried) or on the view's zoom; a tall graph runs off the
  page. 16 graph page shapes were measured (table in the test
  `layout_page::tests::a_click_places_graphs_as_origin_does`). The exact value 1000 x h / w is
  within 1 page unit of every one of Origin's integers; how Origin rounds them was not found
  (e.g. 714.29 became 715, 846.15 became 847, 777.78 became 777), so the test allows 1.01 units.
- Drags measured: two graph drags and one worksheet drag, all rightwards and downwards. Drags to
  the left or upwards were not measured (Argos takes the left edge of the two ends).
- Origin C's `Layout::InsertGraph` (the script route) places the graph by the current view; it is
  not the rule of the window and is not copied.

Argos takes a press held still, or moved no more than 6 screen points, as a click, and places only
with the primary button.

Code: `LayoutPage::click_rect`, `drag_rect`, `layout_view::text_rect`.

## Menus (measured)

Origin's Layout menu: Add Graph..., Add Worksheet..., Set Picture Holder, Clear Picture Holder, New
Table..., Global Speed Control (Argos greys the last four and lists its own drawing items below).
Format: Layout Page... [F2] among others.

Right-click on the page: Paste, Paste Link, Paste Link Transpose, Add Text..., Insert Images From
Files..., Insert OLE Object, Copy Format, Save Format as Theme..., Add Graph..., Add Worksheet...,
New Table.... On the grey ground: the same up to Save Format as Theme..., then Print View, Rotate
Page, Copy Page [Ctrl+J], Global Speed Control, Properties... [F2]. Argos runs Add Text... (the
text goes where the menu was opened), Add Graph..., Add Worksheet..., Rotate Page ("Rotate layout
page", below) and Properties...; the rest is grey. The menus of the objects were not measured.

## When the page's size changes (measured 2026-12-24)

Origin keeps object geometry in page units, and three ways of changing the page size treat it
differently. In all measured cases except LabTalk, an object's top left corner keeps its place as
fractions of the page.

| object | Rotate Page | Layout Page... Width / Height, OK | LabTalk `page.width`, `page.height` |
|---|---|---|---|
| graph | keeps its shape, scaled by new width / old width | keeps its size | unchanged |
| worksheet | stretched with the page (shows other cells) | keeps its size | unchanged |
| rectangle | stretched with the page | stretched with the page | not measured |
| text | keeps its size | keeps its size | unchanged |
| corner | fractions of the page | fractions of the page | page units |

Measured: Rotate Page from the ground's menu twice on a 6400 x 4800 page (graph, worksheet, text)
and twice on 9000 x 3000 (two graphs, one of them resized out of its page's shape, a worksheet, a
rectangle, a text); Width 15 to 20 in, Height 5 to 8 in, then both to 10 in; Origin's integers are
up to 2 page units from the rule. Ellipses, lines and arrows were not measured: Argos treats them
as the rectangle. Argos has no LabTalk `page.width` for layout pages. Code: `LayoutPage::rotate`,
`resize`; raw dumps and pictures: `re-workspace/scratch/t237-layout/rotate/`.

## Editing items (T237 slice 2)

- A click on an item selects it: a blue frame and a square handle at the bottom right corner. A
  click on empty page clears the selection; the topmost item under the pointer wins.
- Dragging an item moves it. Dragging the corner handle of the selected item resizes it, keeping
  the top left corner, to at least 2 % of the page each way. The picture is redrawn at the new size,
  so a resized graph picture can change its shape. The change is made when the button is released,
  as one undo step ("Move layout item", "Resize layout item").
- Delete removes the selected item ("Delete layout item") while no text box has the keyboard.

## Export (T237 slice 3)

- Layout > Export Page as Image... asks for a file and writes the whole page at 300 dpi as PNG,
  JPEG, TIFF or BMP, by the file's extension (`.png` when there is none). The page is white; each
  graph is drawn at the pixel size it takes on the page and laid at its place, so a stretched item
  is drawn stretched (nearest pixel). An item whose graph was deleted stays blank.
- SVG and PDF (T237 slice 7) are drawings: the page in points on its colour, with each item's own
  SVG (the graph's, or the worksheet image's) nested at its place, stretched to its rectangle; the
  ids of every nested picture get an `i<k>-` prefix so clip paths do not meet. The PDF is that SVG
  converted (`render_layout_svg`).
- EMF (T237 slice 9) holds the page picture at 300 dpi as one 24-bit `EMR_STRETCHDIBITS` bitmap
  the size of the page (`render_layout_emf`); text is not text there. The EMF writer draws scene
  pictures the same way, so pictures in graphs (T216) now reach EMF exports too.

## Print (T237 slice 9)

- File > Print... [Ctrl+P] with a layout page active prints the page: on Windows the print dialog
  gets that EMF (as for a graph), elsewhere the PDF goes to the default printer. Printing is not
  run by the tests. Code: `argos_plot::render_layout_raster` /
  `render_layout_image` (`crates/plot/src/layout_render.rs`), `layout_view::write_layout_image`.

## Page properties (measured; code `dialogs/layout_page_setup.rs`)

Format > Layout Page... [F2] opens Origin's "Plot Details - Page Properties" with three tabs. A
greyed control shows Origin's default.

- **Print/Dimensions**: group Dimensions: Width, Height, Units (inch, cm, mm, pixel, point,
  Windows(inch)). A new page reads 10.67 x 8 inch, 27.09 x 20.32 cm, 270.93 x 203.2 mm, 6400 x 4800
  pixel. Group "Use printer default dimensions when printing": Width, Height (both ticked); Print
  Cropmarks (off); Keep Aspect Ratio in Full Screen View (on). There are no paper presets and no
  orientation buttons (Rotate Page is in the ground's right-click menu).
- **Miscellaneous**: Performance: View Mode (Print View, Page View [default], Window View, Draft
  View), Percent of page uncovered to redraw page (30). Drawing order: Draw all layers as a single
  composite (on) / Draw layer by layer. Auto Color of Label Follows Symbol (off). Match Modifiers by
  (for template and copy format): <Offset> [default], Short Name, Long Name, Units, Comments,
  Parameters, Parameters 2 to 10.
- **Display**: Color (None by default). Group Gradient Fill: Mode (None, One Color, Two Colors),
  Color, Direction. Use Master Items (off).

Argos sets Width, Height, Units and Color; OK and Apply are one undo step ("Layout page
properties"). Width and height are kept per page (half an inch to 200 inches). What happens to the
objects is in "When the page's size changes". The point unit's values were not read.

## Worksheets (measured; code `layout_sheet_svg` in `crates/plot/src/sheet.rs`)

Add Worksheet... lists every sheet of every workbook; a click or drag then places it. Origin draws
the sheet's own window look from the top left corner of the box at a fixed scale, showing only the
whole columns and rows that fit; a larger box shows more cells, nothing is stretched. Sizes in
points: column name row 18; Long Name, Units, Comments, F(x)= and data rows 12 each (the label rows
the sheet shows, empty or not); row heading column 64.8; default column 50.4; Arial 9. Column names
read "A(X)", "B(Y)"; head fill (231,222,231), label cells (255,255,206), data grid (198,198,198),
head lines black; labels centred, numbers and row headings right-aligned. First measured with a
1000 x 1000 unit box (1 column, 4 data rows) and a 4000 x 3000 box (4 columns, 24 data rows).

Which rows show (EMF exports of boxes of many sizes, `rows*/` in the scratch folder):

- The rows are the sheet window's, blank ones too: `wks.nrows` of them (a new sheet has 32; data
  beyond that adds rows). A new or 3-row sheet shows rows 1 to 18 in a 3600 x 2400 box and stops at
  32 in a taller one; sheets with `wks.nrows` 10, 13, 14, 15, 16, 18, 20, 25, 31, 33, 40, 50 and
  100 show that many. (Setting `wks.nrows` to 1, 2, 5 or 8 on a new book leaves it at 14.)
- A label row shows only whole: heights 249/250, 349/350, 449/450 and 549/550 units add Long Name,
  Units, Comments and F(x)=.
- A data row shows when its bottom is inside the box (749/750, 849/850, 2449/2450 units). The
  sheet's last row needs 2 units more, for its bottom line: it first shows 2 units past its exact
  bottom with 14, 16 (Long Name and Units only), 17, 20, 32 and 40 rows.
- Columns (not reproduced exactly): 1, 2, 4 and 8 default columns first show at widths of 956, 1376,
  2210 and 3884 units, where the sizes above give 960, 1380, 2220 and 3900. Origin's column heads
  are 205 to 213 device units apart in one export (50.4 pt would be 210), so its widths are rounded
  to pixels. Argos keeps 50.4 pt, so it can leave out a last column that Origin shows when the box
  is up to 16 units (2 pt) narrower than the nominal width.

Not measured: columns of other widths, text columns, sheets with parameter rows, a sheet with
several X columns (Argos then writes "A(X1)" as its grid does).

## Text (measured defaults; code `dialogs/layout_text.rs`)

- Layout > Add Text... asks for the text (several lines) and its size (4 to 200 pt, 22 by default,
  Origin's `fsize` on a layout page of any size); after OK a click on the page places it, its left
  end at the click and its first line centred on it ("Add text to layout"). Origin types the text in
  place with its Text tool; Argos keeps its window.
- The text is laid out as a graph's free text label: Arial, black, lines 1.3 sizes apart, with
  Origin's markup; the box is the text's bounds with a margin of 0.3 size (Argos's own box; Origin's
  was 952 x 207 units for "Hello World"). A double-click on text opens it again ("Edit layout
  text"). It moves, resizes (stretches), deletes and exports like the other items.

## Drawn objects (T237 slice 11)

- Layout > Add Rectangle, Add Ellipse, Add Line and Add Arrow put a black 1 pt object in the
  middle of the page, 30 % of its width and 20 % of its height ("Add drawing to layout"). It fills
  its box: the line stays inside it. A line runs across the middle of the box ("Line
  (horizontal)", what Add Line and Add Arrow make), down its middle ("Line (vertical)"), or
  corner to corner ("Line (down)", "Line (up)"). Unlike pictures it is drawn at its box's size, so a
  resize changes its shape, not its line width. A double-click opens Object Properties: the kind,
  the line colour and width (0.1 to 20 pt), a fill colour for a rectangle or ellipse, and an
  arrowhead at the end of a line (slice 12: filled, 4 line widths long and at least 6 pt, 0.8 of
  that wide, kept inside the box, so a corner-to-corner line is pulled in a little); OK is one undo step ("Layout object properties"). The
  whole box takes the clicks. Stored as `{"kind": "shape", "shape": "rectangle", "color": ...,
  "width": <tenths of a point>, "fill": ..., "arrow": true}` (fill and arrow left out when unset,
  so pages saved before slice 12 load unchanged). Origin draws these with its Tools toolbar (not measured).

## Not yet

- A font/colour toolbar for layout text, arrowheads at the start, dashes on the page, picture holders,
  the greyed controls of the Layout Page window, themes, typing text in place, the objects' own
  right-click menus, and `.opj`.
