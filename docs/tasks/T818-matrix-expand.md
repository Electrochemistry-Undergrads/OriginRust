# T818: Worksheet > Convert to Matrix > Expand (B14 slice)

**Status:** done 2026-12-23, from Origin's documentation, **not measured**. The entry replaces the grey "Extract",
which was a misreading: the owner looked at Origin's menu on 2026-12-23 and it says "Expand". That is the only thing
observed in Origin.
**Size:** S. **Source:** greyed inventory package B14 (Worksheet menu); [T755](T755-matrix-extract-special-filter.md).
**Spec:** `docs/spec/matrices.md` 7n (what is documented, what is inferred and what is Argos's choice).

## Done

- Origin's `wexpand2m`: every few worksheet rows, joined end to end, make one matrix row, or every few columns make one
  matrix column. The usual use is a matrix whose lines were broken in the text file it came in.
- Worksheet > Convert to Matrix > Expand... opens a window with the number (default 1), the orientation (Row or
  Column) and the size of the result. It works on the selected columns or the whole sheet, makes a new matrix book and
  is one undo step.
- `argos matrix convert INPUT -o P --expand N [--order rows|columns]`. The MCP server has no matrix conversion, so
  there is nothing to add there.
- An incomplete last group is kept with an empty rest; the user is told of that, of text that became missing and of
  empty rows and columns that were left out. Numbers that are not whole or below 1, and results over the size limit,
  are refused with the reason.
- The window says that empty rows and columns are left out, gives the largest size that can remain when the number is
  above the rows (columns) there are, and warns above 2,000 matrix columns. It keeps to its sheet and to the selected
  columns that still exist when the document changes behind it.
- `argos_core::matrix_expand`; the last step (empty rows and columns, ranges, labels) is the code of Direct.
- Tests: `crates/core/tests/matrix_expand.rs` (29 reference cases of `tools/matrix-expand-ref.py`, the messages, a sheet
  of 8 million cells, hidden, filtered and masked cells), `ui_tests/matrix_expand.rs` (menu, window, undo, changes
  behind the open window, the size and the warning) and
  `convert_expand_joins_rows_or_columns_and_says_what_did_not_fit` (command line).

## Left

- Measure in Origin: 5 rows x 3 columns with 1 to 15, number 2, both orientations; then with a short column and a text
  cell. This settles the order inside a group (inferred), the incomplete last group, whether empty rows and columns are
  left out, and the names, ranges and labels of the output.
- Recalculate (None or Auto), which one search summary names for Origin's window.
- The matrix window is slow with thousands of columns, because `matrix_view.rs` lays out every column in each frame.
  Older than this task (T755 met it with 2000 x 2000), but Expand reaches it easily: one number turns a tall sheet
  into thousands of columns. The app took about 13 s to start on a matrix of 6,000 columns and take one picture, and
  48 s on 24,000 (busy machine); the conversion itself takes under a second. Drawing only the visible columns is a
  task of its own; until then the window only warns.
