# Import PDF Tables (T463, 2026-11-25; Origin 2021's Import PDF Tables app, Argos's own reader, not measured)

Origin 2021 added an app that extracts table cells from a PDF into worksheets. Origin 2016 has none, and Argos uses no
PDF library: `crates/io/src/pdf_tables.rs` is a small reader of its own.

## Where

- File > Import > PDF Tables... picks one or more `.pdf` files, then a small window "PDF Tables" asks for the
  **Pages** to read (T601): a list such as `1-3, 5, 8-` (commas or semicolons; `8-` runs to the last page; empty, the
  default, reads every page). A list that cannot be read is shown in red and OK stays grey; Cancel imports nothing.
  Each file becomes a new workbook named after it, with no graph. A list that names no page of a file (`7` for a
  two-page file) refuses that file ("it has 2 page(s), none of them in "7""). The pages are kept with the book's
  source, so File > Import > Re-Import Directly (and a book that keeps its data out of the project) reads the same
  pages; `argos import FILE.pdf --pages 2-` does the same from the command line.
- A PDF dropped on the window or opened with Import Wizard / Single ASCII reads every page, with no window; the
  automatic importer recognises a PDF by its `%PDF-` header.
- One worksheet per table of each page that has text, named `Page<n>` after the page's number, or `Page<n> Table<k>`
  when the page holds several tables (T592); pages without text are skipped. The import's summary says how many pages
  were read (the chosen ones) and how many had text, and the pages chosen.

## Reading the file

- Objects are found by their `N G obj` headers (the last definition of a number wins), so files with damaged or
  missing cross-reference tables still read; objects inside compressed object streams (`/Type /ObjStm`) are read
  too. Stream filters read: `FlateDecode` and `ASCIIHexDecode`; a page content stream with another filter is
  skipped with a warning.
- Pages come from the catalog's page tree, in order, with resources inherited from parent nodes (all `/Type /Page`
  objects in object order when there is no catalog).
- Text operators run: `BT`, `Tf`, `TL`, `Tc`, `Tw`, `Td`, `TD`, `Tm`, `T*`, `Tj`, `TJ` (one run per `TJ`, its
  numbers as kerning), `'` and `"`, with `q`, `Q` and `cm` for the graphics matrix.
- A string's text comes from the font's `ToUnicode` CMap (`bfchar` and `bfrange`, the code length from the
  codespace range) when it has one; otherwise a simple font's encoding: WinAnsi (Windows-1252), Standard or MacRoman
  as WinAnsi, with `Differences` read through glyph names (single letters, `uniXXXX`, and the common names of digits
  and signs). Composite fonts without a `ToUnicode` map give no text.
- Glyph advances come from the font's `FirstChar` and `Widths` (half an em when missing), plus `Tc`, and `Tw` on a
  space of a one-byte font.
- Encrypted files are refused with a message; a file with no text (a scanned PDF of pictures) is refused saying so.

## The tables

- Tables side by side (T623): a page splits at a vertical gutter that no text crosses, wider than 2 em (of the largest
  font on the page), when its two sides each have two lines or more and fewer than half the baselines of the side with
  fewer lines also occur on the other side; the widest such gutter, then each side again. The left side's tables come
  before the right side's. The rows of one table line up across the gaps between its columns, so a single wide table
  is never split; a title running across the gutter keeps the page whole.
- A page's lines (below) split into tables where the gap between two lines is more than 1.8 times the page's median
  line gap and more than 1.6 em (of the larger font of the two lines) (T592). A table of one line (a title, a caption
  or a note) joins the table below it, or the one above when it is the last; a page of one line is one table. Each
  table has its own columns.

- Text runs whose baselines lie within 0.35 of the font size of each other are one line; lines from the top of the
  page down are the rows.
- Runs of a line closer than 0.7 em join into one cell, with a space between them when the gap is wider than 0.15 em.
- A column is a band of the page across which the cells of the table's fullest rows (those with the most cells)
  overlap, so left-, right- and centre-aligned columns each make one column (T622; before, the cells of every row made
  the bands, and a title or a header spanning several columns merged them). A cell of another row that overlaps no band
  makes a column of its own. A cell inside one band is placed by its middle; a cell spanning several bands (a title, a
  grouped header) goes to the first band it covers. Two cells of a row in one band join with a space.
- A column whose filled cells are all numbers (a Unicode minus read as `-`) is numeric; otherwise it is text (a header
  above numbers keeps its column as text). The first column is X, the others Y.

## Not done

- Pictures of text (OCR), rotated text, spanning cells kept as one merged cell (they go to their first column),
  side-by-side tables whose rows line up (read as one table), choosing a region of a page, LZW / ASCII85 / image filters, and Type 3 fonts.
