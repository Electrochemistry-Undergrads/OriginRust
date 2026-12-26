# T820: Data cell > Insert Variables... as fixed text (B6 slice)

**Status:** done 2026-12-24, from Origin's documentation, **not measured**. A data cell's right-click Insert
Variables... lists facts about the project, the workbook, the sheet, the column and the imported file, and the
workbook's named cells. The chosen one goes into the cell as a fixed text or number, in one undo step.
**Size:** M. **Source:** greyed inventory package B6 (worksheet data cell).
**Spec:** `docs/spec/workbook-model.md` 13j0a.
**Code:** `crates/core/src/insert_variable.rs` (the list and the writer), `crates/app/src/dialogs/insert_variable.rs`
(the window), `crates/app/src/app/insert_variable.rs`.

## What is documented

OriginLab's Insert Variables page and its worksheet tutorial, read as search extracts: the menu entry on a cell, a list
of workbook, project and import information, a sheet's or column's name or index, and a tick Insert as Link, without
which the cell gets a fixed text or value. Everything else is Argos's choice and is listed in the spec.

## The rule

What the list shows is what the cell gets, and no other value of the column changes. The core decides per entry and
target column whether a text or a number goes in, so `007`, `1e5` and `nan` stay those texts, an index never becomes
a date, and a numeric column that gets a text keeps every number bit for bit.

## Differences from the plan

- A text that reads as a number becomes a number only where the column also shows it with the same characters: `2024`
  stays a text in a column with two decimals or with a scientific format.
- Month and weekday columns are treated like date columns: an index would have shown as `Jan` or `Mon`.
- A named date goes as a day into other date columns, but as text into a time column, which cannot show the day.
- The sheet's long name and the column's comments are listed too.
- The window also says when the cell's formula or link goes, when the grid does not show the cell's value, and what an
  .opj file does not hold: a text of more than 252 bytes, and the format of a numeric column that gets a text.

## Left

- **Insert as Link.** Unknown: which text Origin writes into the cell, and whether the tick is on at first. To settle
  it in Origin: insert Project Name and a column name with the tick on, read the cell with `cell(3,2)$` and after a
  double click; rename the column; save, close and open.
- Variables from the header of an imported file: the importers put them into comments or parameter rows and do not
  keep them on the workbook.
- The column's parameter rows as entries.
- Project variables (B13); Insert Variables of Set Column Values; label cells.
- The number or date format of a Text & Numeric column in .opj files.
- A cell of a Text & Numeric column that is linked (T211) to a cell with a text such as `1e5` reads it as the number
  100000 (T821, spec 13j0); `007` and `nan` stay texts. This is the links code, not this window.
- Whether Origin's Project Path is the folder or the whole file name, and its names of the entries.
