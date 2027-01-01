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
Table..., Global Speed Control (Argos greys the last one and lists its own drawing items below).
Format: Layout Page... [F2] among others.

Right-click on the page: Paste, Paste Link, Paste Link Transpose, Add Text..., Insert Images From
Files..., Insert OLE Object, Copy Format, Save Format as Theme..., Add Graph..., Add Worksheet...,
New Table.... On the grey ground: the same up to Save Format as Theme..., then Print View, Rotate
Page, Copy Page [Ctrl+J], Global Speed Control, Properties... [F2]. Argos puts what Add Text..., Paste,
Paste Link, Insert Images From Files... and New Table... make where the menu was opened (T823, below).
The menus of the objects were not measured, so a right-click on one opens none.

Only the names, places and keys of the entries were measured, not what the entries of T823 do. Still grey:

| entry | why |
|---|---|
| Insert OLE Object | Argos cannot hold another program's object |
| Copy Format, Save Format as Theme... | what a layout page's format covers is neither measured nor described well enough |
| Print View | Origin's exact, slower drawing of the page; Argos always draws the page as it is printed, so the entry would change nothing |
| Global Speed Control | OriginLab: shows every picture in Page View, the faster and less exact mode, whatever its graph window uses; Argos has one way of drawing, so the entry would change nothing |

## Copy Page, pictures, Paste and tables (T823, 2026-12-25)

Nothing in this section was measured in Origin. "OriginLab" marks what its help says about layout pages (read
through a web search on 2026-12-25; the pages themselves could not be opened); the rest is Argos's choice.

**Copy Page** [Ctrl+J], and Ctrl+C with no object selected. OriginLab: a layout page goes to other programs only
as a picture, with Ctrl+C or Copy Page; copied graphs have 40 % of their size unless the size factor is changed.
Argos copies the whole page at 40 % of its size and 300 dpi (1280 x 960 pixels for a new page), through the code of
a graph's Copy Page (graphing 9.6); on Windows the metafile beside the bitmap holds the same bitmap at that size.

**Insert Images From Files...** OriginLab: a picture goes where the page was right-clicked; PNG, SVG, JPG, TIF,
BMP and others can be read; a file over 800 KB is linked instead of stored by default. Argos:

- PNG, JPEG, GIF and BMP, several files at a time (2026-12-31, T823), always stored in the project. No SVG, TIF
  or linked files.
- The top left corner goes where the menu was opened. From the grey ground's menu, the next click on the page
  places one picture (a drag gives it the drag's width). Several files go in one undo step ("Insert Images"),
  the first with its top left corner at the clicked point (or at the last click, or in the middle of the page
  when there was none), each next one 3 % of the page's width and height further right and down (Argos's choice,
  so that they do not cover each other fully; a step turns back at the page's edge and a corner already taken is
  passed, as for a paste); the last one is selected. A picture that failed is named in the same status message as
  the click instruction of a single picture from the ground's menu.
- 96 pixels to the inch, made smaller with its shape kept to fit two thirds of the page, as on a graph page.
- The project keeps the bytes of a PNG or JPEG file as they are, so it grows by about the size of the file. A
  GIF (its first frame) and a BMP are stored as PNG. A photo whose EXIF data says the camera was turned is
  stored upright as a new JPEG (quality 95), since viewers differ in whether they turn it. A CMYK JPEG is
  stored as a new RGB JPEG in the same way, since the PDF writer would show its four channels as stripes.
- A file that cannot be read whole (a JPEG also when its end marker is missing), or with more than 100
  megapixels of 8 bits (400 MB once decoded, so fewer of 16 bits), is refused with a message. A picture that
  is damaged inside a project shows a frame that says so, and an export of the page in any format fails with a
  message that says so.
- It is moved, resized, copied and deleted as the other items. It is drawn into every export and print: SVG and
  PDF hold the picture itself, the others its pixels averaged to their size.
- Layout Page... keeps its size and Rotate Page treats it as a graph.
- Stored as `{"kind": "image", "picture": {"file": <base64>, "width_px": ..., "height_px": ...}}`. A program
  version from before T823 cannot open a project with a picture or a table on a layout page. An `.opj` holds no
  layout pages; the warning names the page and says that its pictures go with it.

**Paste** [Ctrl+V]. OriginLab: a right-click on the layout page pastes what the clipboard holds, a picture copied
outside Origin or a graph copied as an image pastes as a picture, and copied worksheet cells paste as a table. Argos
looks at the clipboard in this order:

1. An object copied on a layout page, while the clipboard still holds what that copy put there (or, when
   nothing could be put there, what it held at the time): the object with its size. Ctrl+C and Ctrl+X on a selected object copy and cut it (Argos's choice; Origin's keys for a
   selected object were not measured). Other programs get its text, or its picture at 300 dpi.
2. Text (not one of blanks only): with tabs in it, or one column of cells just copied in a worksheet, a table; else a text of 22 pt.
3. A picture, stored as PNG and sized as an inserted one. A graph's Copy Page is pasted this way; what Origin
   makes of that is not known.

The page's menu puts it where the menu was opened, the key where the page was clicked last (else in the middle), a
little further along when an object has its corner there: down and to the right, turning back at the edge of the
page that would be crossed, across and down each by itself. The keys do nothing while the Project Explorer has the
keyboard (which it gives up when its panel is no longer on screen) or a window is open. Ctrl or Alt may be let
go up to a second before V. A table of more than 1000 cells and a text of more than
20000 characters are refused. The entry is grey when the clipboard holds none of these.

**Paste Link** [Ctrl+Alt+V] and **Paste Link Transpose**. OriginLab: after Copy Page in a graph window, Paste
Link puts a graph object linked to that window; copied worksheet cells become a table whose cells follow the
worksheet, with rows and columns swapped by Paste Link Transpose. Argos links to what was copied last in Argos, a
graph page or worksheet cells. The graph is placed and sized as by a click after Add Graph.... One cell gives a
text, several a table; they name their cells with the notation a graph's links have (graphing 17.11b), follow
renamed and moved cells in the same way, and are made smaller, not stretched, when a value gets longer than its
box. Such notation typed into a layout text shows the cell's value too.

A text or a table can be many pages high. On screen its picture is never larger than the graphics card's largest
texture and is stretched over its box, so such an object can look soft (Argos's choice).

**New Table...** (the page's menu and the Layout menu). OriginLab, for graphs: a window asks for the numbers of
columns and rows, and a double-click on the table edits its cells. Argos opens its own window for graph tables (8 rows
of 5 cells at first), puts the table where the menu was opened, or at the next click for the menu bar, and opens the
window again on a double-click. A table too large for the screen scrolls in that window. While it is open,
Delete, Ctrl+Z and Ctrl+Y leave the page alone, and OK is refused if the table was changed or removed meanwhile.
Tables are drawn as on graphs, in Arial 12 pt.

**Set Picture Holder** and **Clear Picture Holder** (Layout menu). OriginLab: with a picture selected, the first
shows a placeholder in its place, which makes the window faster to draw, and gets a check mark; a placeholder is moved
and resized as the picture; prints show the pictures all the same; tables have none. In Argos a graph, a worksheet
and a picture file can have one: a grey frame with crossed lines and the name of the window. Only the screen shows it.
Kept with the item as `"holder": true`; one undo step.

Code: `layout_clip.rs`, `app/layout_paste.rs`, `layout_view.rs`, `argos_io::image_import::page_picture`,
`LayoutContent::Image` and `Table`, `argos_plot::layout_picture_raster` and `layout_table_svg`.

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
- T237 dashes and start arrowhead: Object Properties also has "Style", the eight line styles of graph
  lines (graphing 2.1, the same `Dash` list and lengths; written as `stroke-dasharray` in every export),
  and "at the start", a second arrowhead at a line's start (the same head as at the end). A head is
  shortened so that two heads on a line of less than 12 pt do not cross; two heads each keep their 0.8 shape, and a
  single head keeps the width it has on a longer line, so a page that has one head is drawn as before (Argos's
  choice; not measured). Stored as `"dash": "dash_dot"` and `"arrow_start": true`, both left
  out when solid or off, so old pages load solid with no start head and a page that uses neither is
  saved as before. Style list and head size are Argos's choice, not measured in Origin.

## Not yet

- A font/colour toolbar for layout text, the greyed
  controls of the Layout Page window, themes, typing text in place, the objects' own right-click menus,
  linked picture files, SVG and TIF pictures, and `.opj`.
