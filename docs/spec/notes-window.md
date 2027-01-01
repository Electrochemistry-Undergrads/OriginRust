# Notes windows (T154, 2026-11-19, **not measured**)

Origin 2016's File > New > Notes makes a Notes window: a window of free text kept in the project.
It could not be probed (Origin's COM class was unregistered), so this is Argos's version of the
documented behaviour.

- **Making one:** File > New > Notes, or the Standard toolbar's New Notes, adds an empty Notes window
  named `Notes1`, `Notes2`, ... (the first free name), one undo step ("New notes").
- **The window:** one text box over the whole window, plain text in a fixed-width font, with a
  scroll bar.
  - The text is written to the project when the box lets go of the keyboard (a click elsewhere, or
    Escape), as one undo step ("Edit notes"). An undo or redo that changes the text while it is being
    typed wins, and the box shows the project's text again.
  - No formatting, no HTML.
- **Like any window:**
  - It is listed in the Project Explorer (type "Notes") and in the Window menu.
  - Rename (short and long name), Duplicate and Delete work; the title is the short name, with the
    long name after it when there is one.
  - It is saved in the `.argos` project (`"type": "notes"` in `project.json`). With a Notes window
    active the menu bar is the one without a workbook or graph.
- **Origin projects (T470, 2026-11-26, measured in Origin 2016):** an `.opj` written by Argos holds its Notes
  windows (name, text with CR LF line breaks, folder) as Origin 2016 stores them, and opening an `.opj`
  gives its Notes windows (Origin's results log left out); `opj-format.md` 13.15. A long name or comments
  of a Notes window are not written (a warning says so). File > Save Window As refuses a Notes window (there is no window file for it yet). The
  AI live context reports the active Notes window's text.
- **Notes sheets (T188, documented Origin reference 2026-11-30)**. A sheet tab's Add Notes as Sheet adds a
  Notes sheet after the workbook's last sheet, named `Notes` (then `Notes2`, ...), and shows it, one undo
  step ("Add Notes as Sheet"). The workbook shows a plain-text box in place of the grid. An empty sheet
  prompts the user to type a note. The editor saves the text in one "Edit notes" step when it loses
  keyboard focus. The sheet can be renamed, duplicated and deleted like any sheet. Argos saves the text
  in `.argos` as the sheet's `notes_text`. The `.opj` writer warns about omitted Notes sheets and writes
  one empty sheet for a workbook containing only Notes sheets.

  Origin creates a sheet that fits one cell containing a new embedded Notes window. Double-clicking
  the placeholder opens the note for editing. The OriginLab references describe the insertion and
  editing workflow. The native tab name, position and `.opj` representation need a live reference.
  [OriginLab feature note](https://originlab.jira.com/wiki/spaces/main/pages/21692761/Add%2BGraph%2Band%2BNotes%2Bas%2BSheet),
  [Origin Help](https://docs.originlab.com/origin-help/add-graph-matrix-as-wks/#notes-as-sheet)

  Origin 2022b sets new Notes sheets to Origin Rich Text by default. The formatting defaults in the
  installed Origin 2016 still need live verification.
  [OriginLab 2022b release notes](https://www.originlab.com/ReleaseNotes/detail.aspx?id=2022b2ORG-24518%2CORG-24684)
- **Not done:** Origin's Notes formatting and its HTML mode.

## Sticky Notes (T421, 2026-11-24; Origin 2027's Sticky Notes, Argos's own, not measured)

Origin 2027 added searchable, collapsible sticky notes on graph windows, workbooks and single sheets, with colour
choices. Origin 2016 has none.

- **Adding:** Window > Sticky Note on a graph; Window > Sticky Note on Book and Sticky Note on Sheet on a workbook
  (the sheet shown). A new note is empty, yellow and open (one undo step, "Add Sticky Note"); on a window or sheet
  that has one, the command opens it.
- **The strip:** a note is a strip in its colour across the top of its window: a graph's note above the page, a
  workbook's note and then the shown sheet's note above the grid. Open, it has Collapse, its name ("Note", "Book
  note" or "Sheet note"), five colour swatches (Yellow, Green, Blue, Pink, Orange; the note's own outlined), Delete
  Note, and the text box below ("Type a note" when empty). Collapsed, it is one line: Expand, its name and the text's
  first non-blank line ("(empty note)" when there is none), the indicator that the window has a note.
- **Undo:** a run of typing in one note is one step ("Edit Sticky Note"); a colour, collapsing or expanding, and
  Delete Note are a step each.
- **Search:** Find in Project searches the notes' text with the notes windows (the Notes switch), as attribute
  "Sticky Note" of the Graph, Book or Sheet.
- **Model:** `argos_core::sticky::StickyNote` (text, colour, collapsed) in `Graph::sticky`, `Workbook::sticky` and
  `Worksheet::sticky`, saved in the `.argos` file; a sheet's note moves with the sheet. `Project::add_sticky_note`,
  `edit_sticky_note`, `remove_sticky_note`, `sticky_notes`.
- **Project Explorer (T450):** a window with a note (a graph's, a workbook's or one of its sheets') has a small square
  in the note's colour at the corner of its icon, and the note's first line ("Note: ...") in its row's tooltip.
- **Matrices and layouts (T460):** Window > Sticky Note on a matrix book or a layout page pins a note to it, shown
  as a strip ("Note") above the matrix or the page, and marked in Project Explorer like the others.
- **Not done:** several notes per window, placing a note inside the window, and notes in `.opj` files.

## Linked reports (T439, 2026-11-25; Origin 2019b's linked HTML/Markdown reports, Argos's own, not measured)

Origin 2019b builds reports with live links to result values, metadata and figures and exports them as web pages.
Origin 2016's Notes window has no links. In Argos a Notes window's text is the report.

- **Links:** `%([Book1]Sheet1,B,3)` (Origin's worksheet cell substitution, with its optional format, `,.2`) is that
  cell; `$(formula)` is the first value of a formula read against the project, such as
  `$(mean([Book1]Sheet1!col(B)))`. Parentheses inside quotes do not end a link. A link that cannot be read shows
  `[link error: <the formula's message>]` in its place. `$` or `%` not followed by `(` is plain text. A text cell
  gives its text as it is (`007`, `1e3`; nothing for an empty cell or a row past the end), and the link's format
  counts, with `W` for the column's own (a date is a date). A number without a format has 5 digits as before
  (2026-12-23).
- **Figures:** a line that is only `![caption](Graph1)` is graph Graph1 (short name, ignoring case) as a figure.
- **Preview:** the Notes window has Edit and Preview above its text. Preview shows the report resolved, so the
  values follow the project: `# ` lines as headings, `## ` and `### ` lines bold, a figure as a box with the graph
  drawn in it (T459; as wide as the window allows, at most 480 points, redrawn when the project changes) or "Figure:
  no graph is called X", and its caption in italics. Bold and italic text (T439, below), lists and tables are shown
  formatted.
- **Export Report...:** asks for a file (Web page `.html`, or Markdown `.md`). The figures' graphs are written beside
  it as `<file name>_<graph>.png` at 150 dpi. The HTML has the window's title, `#`/`##`/`###` headings, paragraphs
  split by blank lines (lines joined with line breaks), lists, tables (with borders, only when there is one), bold
  and italic, escaped text and each figure as an image with its caption.
  The Markdown is the resolved text with the figure lines pointing at the PNG files.
- **Batch reuse (T583, 2026-11-30):** File > Batch Processing... lists the project's Notes windows under Report for
  Each File. With one chosen, its links to one book (Its links to book: the first book its links name, editable) are
  re-pointed at each book the batch makes (every `[Book]` of that book, letter case ignored), and the report is
  written into the chosen Folder as `<file name>.html` (or `.md`, with its figures beside it as above), one per file.
  The Notes window itself is not changed. Delete Intermediate Books is off and greyed while a report is chosen, as
  the reports read those books. The status line counts the reports written. `argos batch --report NAME
  --report-folder DIR` does the same from the command line (workbook-model 13p); both write through
  `argos_ops::report::write_file_reports`.
- **Rich text (T439, Argos's choice, not measured):** the Preview and the HTML show `**bold**` and `*italic*`,
  also in headings, bullet lists `- ` or `* `, numbered
  lists `N. ` (the number typed on the first item, the next ones counting on, as the HTML `start`; Argos's choice),
  and pipe tables (a line with `|` and a separator line of `-` and `:` cells; `\|` is a pipe inside a cell; short
  rows are filled, long rows cut). One level only. Structure is read from the text as typed, before links are
  resolved, so a value from a link is never a list or emphasis; its text is escaped in HTML. The Markdown export is
  the text as typed with the values (`core/report_text.rs`). In the Preview a blank line between blocks shows as one
  line of space, a list item wraps, and a table cell is not wrapped so that its header stays whole; a table
  wider than the window scrolls sideways.
- **Which stars are marks (T439, Argos's choice, not measured):** a mark opens only at the start of the text, line or
  cell, or after a space, `(`, `[`, `{`, an opening quote or a long dash (a straight quote or a hyphen only where it
  begins a word itself); it closes only at the end, or before a space, `. , ; : ! ? ) ] }`, a quote or a long dash. So
  a star in a formula stays: `2 * 3`, `a*x + b*x`, `x**2`, `[m]*[s]`, `|x|*|y|`. Also never a mark: a star alone between
  brackets or quotes, one of a file pattern (`*.csv`, `*.*`, `run_*`), one that is a whole folder (`data/*/raw`), and three or more
  stars together. An unmatched mark stays as typed. `\*` is a star, but in a Windows path both characters stay: after a
  drive or another folder (`C:\runs\*`), and after a plain word when the star begins a file pattern (`runs\*.csv`) or is a
  whole folder before another (`runs\*\raw`).
- **Not done:** links by fit-report name, metadata links.

