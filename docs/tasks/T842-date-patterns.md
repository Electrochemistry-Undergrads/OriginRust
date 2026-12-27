# T842: Date and time patterns: typed patterns and a type per column in the ASCII import, Custom Display of date columns

**Status:** claimed 2026-12-27 (cloud session, `claude/sleepy-brown-d0b0im`).

Size: M

## Goal

Text files with dates that Argos does not recognise (`Mar-01-2026`, `20260301`, `20261111 134510`) or reads in another order (`26/03/01` as year first) can be imported as dates:
1. **date patterns** typed by the user, tried on every column (`MMM-dd-yyyy`);
2. a **choice per column** in the ASCII import: Automatic, Number, Text, or Date with a pattern;
3. the same patterns as **Custom Display of a Date, Time or Date and time column** in Column Properties, which also reads typed or converted text by the pattern.

Without a pattern and without a column choice every import stays exactly as it is. The custom *number* format is done (T810).

## Origin facts (OriginLab's published help, nothing measured)

- [documented] origin-help/impasc-options and impwiz-asc-datacolspage: Custom Date Format and Custom Time Format: "Select a date format from the
  dropdown list, or type in a custom date format string, and then click Apply."
- [documented] Import Wizard, Data Columns: right-click a column heading > Set Format (or Set Designation). For a column set to Date a pattern can be
  chosen; it is then also the display format of the column in the worksheet. The settings belong to the import filter.
- [documented] origin-help/wkscol-datetime, the letters: `M MM MMM MMMM`, `d dd ddd dddd`, `y yy yyyy`, `h hh` (12 hours), `H HH`, `m mm`, `s ss`,
  `#` to `####` after the seconds, `t tt` (A, AM). Literal text stands in single quotes: `yyyy-MM-dd'T'HH:mm:ss`. They are case sensitive.
- [documented] Same page: at most 60 characters; no TIME-DATE-TIME or DATE-TIME-DATE; a format made in Column Properties appears in the
  import's list too. If no built-in display matches the text of a column, Column Properties > Format Date > Display Custom Display with the typed pattern reads it.
- The twelve ready patterns of Origin's list are in `docs/spec/import-ascii.md` section 8.

**Argos's choices**
- One list for dates, times and both. The user's patterns are kept in the import settings (`AsciiOptions`), so the import theme and "last used" remember them;
  there is no separate global list.
- A pattern of the list makes a column a date only when **every** filled cell (no-value markers aside) fits it. The user's patterns are tried first, in their order, then today's detection.
- A column that is *set* to a pattern becomes a date column in any case: a cell that does not fit becomes a missing value, with a warning that gives their number and the first such row.
- Column numbers are positions in the file, from 1, before Partial Import. The choice holds for every file and every block of the import.
- Two-digit years: 00 to 44 are 20xx, 45 to 99 are 19xx (as measured for the import, T315).

## What the code has

- `crates/expr/src/date_fn.rs`: `format_tokens`, `read_format(text, format)`, `parse_date`, `parse_time` already read text by Origin's letters
  (private; used by the formula functions `date(text, format)` and `time(...)`). Reuse them: **do not write a second reader**. They take `/`, `-` and `.` for each other and let the time be left out at the end: keep that.
- `crates/expr/src/numfmt.rs` (public module): the display side. `NumberFormat::Custom(FormatCode::new("Dyyyy-MM-dd"))` shows a date column, `THH:mm` a time column (`crates/core/src/format.rs`). A code has at most 64 characters.
- `crates/core/src/datetime.rs`: `parse(text, order)` (today's detection). `crates/core/src/column.rs`: `set_cell_text` (typed cells) and `convert_storage` (Text to Numeric reads numbers only, so **text dates become missing today**).
- `crates/io/src/ascii.rs`: `AsciiOptions` (`dates`, `date_order`); `NumStyle` + `classify` + `looks_like_date` (which rows are data); `parse_block` (builds a column: `detect_date_column`, then numbers, then text); `a.source_columns[j]` = position in the file (from 0) of imported column j; `ImportSelection`.
- `crates/ops/src/read.rs` (`ReadSettings`, `ascii_options`), `crates/ops/src/themes.rs` (`apply_ascii`), `crates/ops/src/args.rs` (`--dates-as-text`, `--day-first`), `crates/cli/src/commands.rs` (~115), `crates/mcp/src/{schemas,tools}.rs` (`dates`, `date_order`).
- `crates/app/src/dialogs/import.rs`: `ascii_page` (row "Dates and times"), `preview_ui` (one header cell per column, with its Import box). The Import Wizard uses both.
- `crates/app/src/dialogs/column_props.rs`: `kind_of`, `choose_kind`, `format_rows`; `custom_format.rs`: the text box with sample and reason.

## Steps

1. **expr.** New public module `date_pattern.rs`: `ReadPattern::new(&str) -> Result<ReadPattern, String>`, `read(&self, text) -> Option<f64>`, `has_date()`, `has_time()`, `code() -> String` (`D` or `T` + the pattern). Refuse, with a reason: empty; more than 60 characters; no date or time letter; a letter outside quotes that is no specifier; `q` or `D` (not readable); a date without day, month or year; a date part on both sides of the time or the reverse; an unclosed quote.
   `read` uses `read_format`, needs the whole text, rejects month 13, 30 February, hour above 23 (with a date), minute or second above 59. `h` without `t` is read as a 24-hour number (Origin's own list has `hh mm ss.##`).
2. **io.** `AsciiOptions.date_patterns: Vec<String>` and `column_reads: BTreeMap<usize, ColumnRead>`, `enum ColumnRead { Number, Text, Date(String) }` (Automatic = no entry). An unreadable pattern stops the import with its reason.
   - Finding the data rows: a cell that fits one of the patterns (list or column choices) counts as `Cell::Date`. Give `NumStyle` a reference to the compiled patterns (`NumStyle<'a>`; it must stay `Copy`), so that `classify` sees them. With an empty list the only cost is one `is_empty`.
   - `parse_block`: the column's choice first, then the list, then today's code. `20260301` fits `yyyyMMdd` before it is a number. `Number`: no date detection, text cells stay text cells as today. `Text`: the text as in the file, leading zeros too. `DateImport::AsText` switches the list off, not a column's own Date.
   - The column's format is `Custom(code())`; when a built-in `DatePattern`/`TimePattern` has the same letters take that one.
3. **ops, CLI, MCP.** `--date-pattern P` (repeatable) and `--column-type N=number|text|date:P` (repeatable), `ReadSettings` and `apply_ascii` both ways. MCP `import_files`: `date_patterns` (array), `column_types` (object "2": "date:dd.MM.yy").
4. **Import window.** Row "Date patterns": a text box, one pattern per line or separated by `|`, with the reason under it when one cannot be read, and a menu with the twelve ready ones. In the preview header a small combo per column: Automatic, Number, Text, Date...; Date shows a pattern box. The preview column j is file column `ImportSelection`-position j (add a method there and test it).
5. **Column Properties.** For the kinds Time, Date, Date and time the Display list gets "Custom Display" at its end; the box shows the pattern without the leading `D`/`T`. `kind_of` gives these kinds for a custom date or time code (`meaning()`), so that reopening the window shows them. On OK a Text column that becomes a date column is read by the pattern first, then by `datetime::parse`, then as a number; `set_cell_text` does the same for a column with a custom date code. It is one undo step, as now.
6. **Docs.** import-ascii.md section 8 (new paragraph), workbook-model.md (Custom Display of dates), rows "Date and time detection" and "Column data formats" in feature-parity.md; task row and brief.

## Reference numbers (Python `datetime`, day number = days since 1970-01-01 + 2440587)

| text | pattern | value |
|---|---|---|
| `Mar-01-2026` | `MMM-dd-yyyy` | 2461100 |
| `26/03/01` | `yy/MM/dd` | 2461100 |
| `20260301` | `yyyyMMdd` | 2461100 |
| `02-12-26` | `dd-MM-yy` | 2461376 |
| `20261111 134510` | `yyyyMMdd HHmmss` | 2461355.5730324076 |
| `Nov 11, 2026 1:45 PM` | `MMM d, yyyy h:mm tt` | 2461355.5729166665 |
| `31/12/99` | `dd/MM/yy` | 2451543 |
| `02.01.44`, `02.01.45` | `dd.MM.yy` | 2467616, 2431457 |
| `13-45-10.250` | `HH'-'mm'-'ss.###` | 0.5730353009259259 |

(absolute 1e-9). `30.02.2026`, `2026-13-01`, `25:00` with a date and `1.3.2026 x` are not read.

## Tests

- expr: the table, each refusal, and that every value written with `FormatCode` of the same pattern reads back.
- `ascii.rs` tests: names line + `Mar-01-2026,1.5` rows keep their header; `26/03/01` with the pattern `yy/MM/dd` is 2461100 and without it stays what it is today; one bad cell with the list stays text, with the column's choice is missing + warning; column choice `Text` keeps `007`; `Number` on a `yyyyMMdd` column; partial import from column 2 with a choice for column 3; two blocks; default options give the same result on the existing test files.
- A theme with patterns saves and loads; an old theme file loads. CLI and MCP one each. Window: choose Date in the preview, import; Column Properties text to Date with a pattern, undo.

## Don't

Do not change `datetime::parse`, the measured day/month rule or the formula functions' results. No new detection by guessing.

## Left out

Set Designation per column, Keep target column format, Global Custom formats in Preferences, weekday numbers, day-of-year (`DDD`) dates, patterns for the Excel import and for pasting, a list shared by all projects.
