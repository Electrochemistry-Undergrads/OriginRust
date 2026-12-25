# T824: Wide matrix windows, and windows that outlived their project

**Status:** done 2026-12-25. Argos faults; nothing here was measured in Origin (**not measured**).
**Size:** S. **Source:** two faults of the app found in review.
**Spec:** `docs/spec/matrices.md` section 7a.

## A: the matrix window with many columns

The window laid out every column of the sheet in each frame. It now lays out only the columns and rows in
view (`crates/app/src/matrix_view.rs`); the table widget was replaced by a grid of its own inside one scroll
area, as the widget has no way to skip columns. Kept: dragged column widths, double click to fit (now to the
number and the cells in view), scroll bars of the full size, fixed headers, editing with Enter, Tab, a click
elsewhere or Esc, and the sheet tabs. The window has no coordinates row, context menu or scroll-to-cell
command.

Found in review of the grid and fixed: a column narrowed at the right end of a wide sheet kept shrinking
while the mouse stood still; typing in a cell did not bring it out from under the numbers or back into view;
rows and columns were unevenly placed or overlapped from a few million; and the scroll position was kept for
another project's matrix window of the same id.

Time of a frame in a UI test (test build, without painting on a screen):

| rows x columns | before | after |
|---|---|---|
| 4 x 100 | 4.1 ms | 1.7 ms |
| 4 x 2,000 | 59 ms | 1.7 ms |
| 4 x 10,000 | 484 ms | 0.9 ms |
| 200 x 100 | 8.6 ms | 1.0 ms |
| 200 x 2,000 | 282 ms | 1.0 ms |
| 200 x 10,000 | 1,103 ms | 1.0 ms |

Run `timing_of_a_wide_matrix_window` (ignored) to print it again.

## B: windows of the project that was open

`reset_views` did not close many windows, Define Name and the Name Manager among them, so what was typed in
one could be written into the project opened next (window and column ids start again in every project). It
now closes or clears every `Option` field and per-window map that holds something of a project, and
`dialog_open` counts the windows that were missing from it, so the sheet's keys rest while they are open.

Also forgotten: the tool of Repeat Last Analysis (it can hold column ids), and the Project Explorer's folder,
highlighted rows and Favorites view (the search box since T825) and the Object Manager's selection (Delete would have acted on the new
project's window of the same id). Full Screen ends.

`every_window_of_the_app_is_closed_with_the_project` reads the app struct and fails for a new `Option` field
or `HashMap<WindowId, _>` that is in neither list. It does not see fields of other types.

Not closed with the project:

- `path`, `foreign_source`, `recovered_from`: where the project came from, set by whoever replaces it.
- `jump_after_open`, `jump_now`, `pending`, `pending_path`, `pending_sample`: what is to be done with the
  project being opened, or after a question is answered.
- `active`: follows the front window in each frame.
- `find_files`, `sample_projects`, `template_manager`, `fit_builder`, `fit_organizer`, `filter_manager`,
  `import_menu_dialog`, `options`, `autosave_dialog`, `recovery_offer`: windows and settings of the program or
  of files on disk.
- `message`, `logged_message`, `update_check`, `import_folder`, `open_menu`: messages, the update check and
  start-up hooks.
- `copied_page`: the size of the picture on the clipboard.

Closed but not counted by `dialog_open`, as they are no window that holds the keyboard: the per-window maps,
`formula_pick`, `cond_range_pick`, `anchor_graph` and `flash_hint` (a suggestion shown while typing).

## Left

- The Project Explorer's sort order stays when another project is opened.
- At millions of rows or columns the scroll offset itself is rounded (spec section 7a).
- From about 4 million rows on, the column numbers shift at the end of the matrix; from about 40 million they are gone.
- In a column wider than the window, the view does not follow the text that is typed when the cell's right end is out of
  view. The value lands in the right cell.
- The scroll bar lies over the lower half of the last row and the right edge of the last column and takes a click there.
