# T07: Worksheet export and clipboard as Origin

**Status:** done, merged (`826f390`) (export measured and matched, export window added); clipboard separators/quotes/line breaks round-trip (workbook-model 13.4); Origin 2016 Copy/full-precision/label defaults measured and numeric missing/F(x) rows matched (13.4a); Windows displayed/15-digit Unicode text plus private lossless worksheet format implemented (13.4b). Other platforms retain lossless text fallback. **Size:** S. **Branch:** `sheet-export`. **Model:** Sonnet.
**Detail:** audit E "Different" (export paragraph) and "Partial" (clipboard).
**Spec:** `docs/spec/import-ascii.md` (export, search "expASC"), `docs/spec/workbook-model.md`.

## Today

- `crates/io/src/export.rs` `write_delimited`: missing values as an empty field; numbers in General,
  Decimal, Scientific, Significant columns as shortest round-trip text, ignoring the column format
  (dates/times are written as shown); user parameter rows left out; active sheet only; delimiter
  from the file extension; no options window. Called from `app.rs` (search "export" near the File
  menu handler).
- Clipboard (`crates/core/src/clipboard.rs`) copies displayed text (5 decimals for General) and
  includes parameter rows in "copy with label rows". So export and copy disagree.
- General format: `NumberFormat::format` doc says 9 significant digits (`crates/core/src/format.rs`),
  but grid and copy use `shown_text` in `column.rs` (5 decimals between 1e-4 and 1e15, else 5
  significant digits).

## Origin facts

- Origin's default text for a missing value in export is `--` (wm s8 in the spec; **not run in
  Origin**: measure with `expASC` via `tools/origin-ref/run-labtalk.ps1` before changing).
- Export options in Origin (expASC): which label rows, delimiter, numeric display "as displayed" or
  full precision, whole book or one sheet. Measure the defaults.

## Steps

1. Measure expASC defaults on a sheet with a missing value, a 7-digit number in General, a Decimal:2
   column and a parameter row. Record in import-ascii.md.
2. Make `write_delimited` follow those defaults; add an options struct field per measured choice; a
   small options window in the app (Origin's layout from the spec).
3. Fix the `NumberFormat::format` doc or code so the 9-vs-5 digit statement is true.

## Done when

Export of the probe sheet equals Origin's file byte for byte (except line endings if Origin differs
by OS); checks pass.

## Result (branch `sheet-export`)

Origin's `expASC` defaults are in `docs/spec/import-ascii.md` section 13.1 (raw files in
`re-workspace/scratch/sheet-export/`). Export now writes `--` for missing values, 15-digit full precision
(`format_full_precision` in `crates/core/src/format.rs`), CR LF lines, Origin's label-row order, quoting
and separators; the File > Export Worksheet window (`dialogs/export_sheet.rs`) sets the options.
Copy's private transport keeps shortest round-trip text so a paste reads back the same bits;
Windows external text uses displayed/15-digit precision as measured below. The `.csv`
whole-book export and Origin's `select`/`addxcol` options are not implemented.

Clipboard follow-up (2026-11-14): Copy/Cut now quote text fields so commas in one column do not
paste into extra columns, and tabs, line breaks and quotes survive instead of being flattened.
Paste detects separators outside quoted fields and handles quoted one-column/multiline text.
Core regressions and new/imported-table UI coverage exercise the complete round trip and undo.
See workbook-model.md 13.4 for limits; this is an Argos correctness fix, not measured Origin parity.

Origin clipboard follow-up (2026-11-14, `codex/t07-origin-copy-defaults`): the real Origin 2016
Copy, Full Precision, Including Labels, Labels Only and Formula Only menu commands were run on
synthetic data under the reference lock. Copy uses displayed digits; Full Precision writes 15
significant digits; missing numeric cells are `--`; label copies contain Long Name, Units,
Comments, F(x) even when empty, then user parameters and data. Raw Unicode clipboard text uses
tabs/CRLF without a terminal newline. A real `csetvalue` formula confirmed the fourth label row.
The measurements, current-version documentation and explicit limits are in workbook-model 13.4a;
local raw evidence is `scratch/t07-origin-copy-defaults/`.

Argos now matches numeric missing tokens and retains the empty formula-label row; tests cover
Numeric/Mixed versus Text, label ordering, the 15-digit reference formatter, exact internal
numeric round trips and new/imported-table Copy/Paste/Undo. User parameter order still follows
Argos's displayed alphabetical order; quoting protects table boundaries. Windows transport
is described below; other platforms retain the existing lossless text fallback.

Windows formats follow-up (`codex/t07-clipboard-formats`, 2026-11-14): the existing `clipboard-win`
dependency publishes displayed text for Copy/Cut or 15-digit Full Precision, plus a named private
lossless worksheet format. Both new/imported UI paths preserve exact finite values and missing
cells through normalized paste events, Cut and Undo. Empty text rows survive, and Alt/Shift Copy
events retain their native shortcut behavior. A real Windows two-process probe verified both
formats, survival after writer exit, raw/normalized events and Unicode-only external replacement;
the scratch wrapper restored the prior clipboard data object. Schema, limits and non-Windows
fallback are in workbook-model 13.4b. No graph clipboard, dependency/build-resource or other
sessions' implementation was changed.
