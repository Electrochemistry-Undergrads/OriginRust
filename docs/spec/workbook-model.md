# Workbook / worksheet / column data model

Source tags: **[F]** installed file, **[W]** public OriginLab documentation (docs.originlab.com, paraphrased), **[I]** inference, **[?]** unknown, check against running Origin.

## Summary

- A project holds folders; folders hold windows (workbooks, graphs, matrix books, layouts, notes). A workbook holds worksheets (sheets); a sheet holds columns; a column holds cells of one data type.
- Every window and every column has a **short name** (restricted, used in formulas) and an optional **long name** (free text, used as a display label).
- A column carries label rows above the data: long name, units, comments, parameters, user parameters, plus a formula row and sparkline row. These are text attributes of the column, not data cells.
- Each column has a **plot designation** (X, Y, Z, X error, Y error, Label, Disregard, Group, Subject) that decides how plots and analysis interpret it. A Y column finds its X by position.
- Numbers are stored as 64-bit doubles by default; "missing" is a reserved double value shown as "--".
- Calculated columns come from "Set Column Values": a formula applied to a row range, optionally re-evaluated automatically when inputs change.
- Priority P0 for the owner: workbook/sheet/column naming, long name + units rows, X/Y designations, missing values, Set Column Values with simple formulas (scale, offset, subtract baseline, current density = I / area).

---

## 1. Containment (P0)

| Level | Notes | Source |
|---|---|---|
| Project | One document. Contains a tree of folders (Project Explorer). Windows live in exactly one folder. Saved as .opj / .opju. | [W] |
| Folder | Nestable; one root. A folder holds windows only, name unique among its siblings (inference). | [W][I] |
| Window | Types: workbook, matrix book, graph, layout, notes. Each has a short name, a long name, and a comment. | [W] |
| Workbook | One or more sheets (worksheets and/or matrix sheets in a matrix book). Up to 4096 sheets. | [W] origin-limitation |
| Worksheet | A grid of columns x rows plus label rows. | [W] |
| Column | One-dimensional array of cells with a format, a designation and label rows. | [W] |

Cells in a sheet are addressed by column and row. Different columns may have different lengths; the "length" of a sheet is the longest column (inference).

## 2. Names and limits (P0)

| Item | Rule | Source |
|---|---|---|
| Book (window) short name | at most 13 characters, letters and digits only (underscore is tolerated in practice **[?]**), must be unique in the project; auto-generated names look like Book1, Book2. | [W] restrictions-on-object-name, origin-limitation |
| Book long name | free text, up to 30,000 characters (an older source says 5,506). Not required to be unique. | [W] |
| Worksheet (sheet) name | the quick-help page says 32 characters incl. spaces; the limits page says 64. Use 64 on read, 32 to be safe on write. Default names Sheet1, Sheet2. Sheet label, comment up to 30,000 characters. | [W] (conflict, **[?]**) |
| Column short name | at most 18 characters, letters/digits, must start with a letter or digit, no spaces or special chars; unique inside a sheet. | [W] |
| Column long name, units, comments, parameter cells | free text up to 30,000 characters each. Long name need not be unique. | [W] |
| Book short name + column short name | sum must be at most 23 chars (legacy rule from old "Book_Col" notation). | [W] |
| Rows per column | up to 1,000,000,000 (limited by memory). | [W] |
| Columns per sheet | up to 65,504. | [W] |
| User-defined parameter rows | up to 128. | [W] |
| Text cell | up to 799 characters (text format); Text and Numeric format up to 3799 chars. | [W] |
| ASCII import | up to 18,002 columns, 200,000,000 rows. | [W] |

Short names of columns: by default Origin auto-assigns them by "spreadsheet cell notation": A, B, ... Z, AA, AB, ... (like a spreadsheet). In that mode the names follow the column position and cannot be edited; turning the notation off (sheet property) allows arbitrary short names such as "Time" or "Potential". New columns added get the next unused name. If a requested name exists, a generic name is used. [W basic-worksheet-column-operation] Since Origin 2017 short names are alphabetic by default.

## 3. New worksheet default shape (P0)

Default workbook template ("Origin" prototype): one sheet named Sheet1, two columns: A with designation X, B with designation Y, a visible block of about 30 empty rows (empty columns have no data, length 0). Label rows shown by default: Long Name, Units, Comments, plus the F(x) formula row (inference from the GUI). **[I]**, shape not read from a file. The default new-column designation is Y. Number format default: numeric double, "Default Decimal Digits" display. Check template contents with running Origin **[?]**.

Template files for new windows live in the user files folder (e.g. `OriginLab/2016/User Files/*.otw`); the `Origin.ini` entries `[Data] Double=1` (double precision data, 0 = single precision) is the only data-model setting there. [F]

## 4. Column label rows (P0)

| Row | Label code (LabTalk) | Meaning |
|---|---|---|
| Long Name | L | display name; used as axis title on plots by default |
| Units | U | measurement unit text; combined with long name for axis titles "Long Name (Units)" |
| Comments | C | free text |
| Parameters (system) | P1, P2 ... | column parameters (e.g. analysis results stamped on the column) |
| User parameters | D1, D2 ... (user-named rows) | user-defined named rows; first can be renamed; max 128 |
| Sampling interval | (row) | shows the X increment of a column with no explicit X (P1) |
| F(x) formula row | F | holds the Set Column Values formula text |
| Short name | G? (set via name) | see section 2 |
| Sparklines | (row) | tiny line chart per column (P2) |

The row labels `L`, `U`, `C`, `P1`, `D1` come from the `[L]`/`[U]` bracket syntax like `col(1)[L]$` [W]. Which label rows are displayed is a sheet property (`wks.labels()` takes a string of codes such as `LUCP1D1`). [W]

## 5. Plot designations (P0)

| Designation | Short symbol (list) | LabTalk numeric type code | Meaning |
|---|---|---|---|
| X | X | 4 | independent values |
| Y | Y | 1 | dependent values plotted against X |
| Z | Z | 6 | third dimension (3D, colour map, contour); uses X on its left only |
| X Error | xEr± (M) | 7 | error bar size in X |
| Y Error | yEr± (E) | 3 | error bar size in Y; attaches to the Y column immediately to its left |
| Label | L | 5 | text/number labels for points of a Y column (legacy approach) |
| Disregard | N | 2 | never plotted, even if selected |
| Group | G | 8 | category for statistics |
| Subject | S | 9 | subject id for repeated measures |

[W] wkscol-setdesignation and worksheet column options. A value above 9 is invalid.

How a Y column finds its X [W]:
1. If the sheet has exactly one X column, that X is used for all Y columns on either side of it.
2. If there are several X columns, each X covers the Y and Z columns to its right, up to the next X.
3. In a non-adjacent selection, a selected X column is used; if none is selected, search to the left of the Y first, then to the right (Z only searches left).
4. If there is no X column, the X values are the row index or the column's sampling interval (start value and step; section 13d). A column with an interval plots at it even when an X column stands to its left.
5. X error columns associate with the nearest X on the left, else the right.

The header shows the designation in parentheses after the short name, e.g. "A(X)", "B(Y)"; Disregard shows only the short name. Pattern shorthand for setting many columns: `XY` repeated, `3(XY)`; leftover columns become Y. [W] The default designation list in the import filters is "XY" (CSV) [F].

## 6. Column data formats (P0)

| Code (worksheet -f, LabTalk) | Code (Origin C / Python) | Format | Notes |
|---|---|---|---|
| 1 | 0 | Numeric | numbers only; text typed in becomes missing |
| 2 | 1 | Text | any text; not usable in calculations; 49 chars default, up to 799 |
| 3 | 2 | Time | stored as day fraction |
| 4 | 3 | Date | stored as day count |
| 5 | 4 | Month | 1-12 or names (abbreviations OK if unique) |
| 6 | 5 | Day of Week | three display options (full name, abbreviation, first letter) |
| 7 | 9 | Text & Numeric | default for every designation except Label; text counted as missing in calculations; up to 3799 chars |

[W] The two numbering schemes differ; the Rust model should use its own enum and map when reading files. The legacy import filters both write format code 9 = Text & Numeric. [F] Extra display-only kinds: Color (cell fill from index 1-24 or HTML code), Binary (only 1/0). [W]

Display options for Numeric and Text & Numeric:

| Option | Meaning | Default |
|---|---|---|
| Display mode: Decimal | normal notation; switches to scientific automatically for values below 1e-3 or above 1e6 (thresholds adjustable) | default |
| Scientific | exponent form such as 1E3 | |
| Engineering | metric suffix (1k, 1.0M), case sensitive | |
| Custom | user-defined formats saved in the project. Argos (T810): Display > Custom Display with a Custom Format box; the strings are those of expression-language.md "Custom numeric formats"; the cell keeps its number and editing shows it | |
| Digits mode | default digits from the global setting; or set decimal places (n digits after the point); or significant digits | default digits; if blank, 5 decimal places for double |
| digits value | LabTalk `digits`, `digitMode`; -3 = "free format" in the old worksheet command | |

Display never changes the stored value. A cell too narrow for the number is rounded for display before "###" is shown (since 2020b). [W]

Date/time: a Date/Time column stores a double: whole part = day count in a Julian-day-based system (valid range 0100-01-01 to 9999-12-31), fraction = time of day; the zero point is noon on 4713-BC Jan 1 with a 12-hour offset in the default system; newer systems exist (not in 2016). Precision about 0.0001 s. Display tokens: M MM MMM MMMM, d dd ddd dddd, D (weekday 1-7), y yy yyyy, q, h hh H HH, m mm, s ss, # to #### fractional seconds, t tt (AM/PM), DDD for day count (IRIG-style); literals in single quotes; custom strings up to 60 chars. [W] (P0 only if the owner imports time-stamped logs.)

### Observed in Origin (black-box runs, 2026-11-12) [F]

Runs went through `tools/origin-ref` (`run-labtalk-lines.ps1`) on inputs we made ourselves.

- **Date numbers.** `date(2026,11,11)` is 2461355, `date(1970,1,1)` is 2440587, `date(1900,1,1)` is 2415020 and `date(2000,1,1)` is 2451544. So a date at midnight is a whole number, equal to the number of days since 1970-01-01 plus 2440587 (the astronomical day number minus one). A date with a time is that whole number plus the day fraction: 2026-11-11 13:45:10 is 2461355.5730324076. A cell holding 2461000.5 shows as 11/21/2025 (the whole part picks the day; .5 is noon of that day). Argos stores exactly this number, so that a later `.opj` writer produces what Origin reads.
- **Time of day.** `time(13,45,10)` is 0.57303240740740735, the fraction of a day. A Time column holds only the fraction. Fractional seconds are kept (13:45:10.250 imports as 0.5730353009).
- **Format codes in LabTalk.** `wks.col1.format` is 3 for Time, 4 for Date and 7 for Text & Numeric (the default of an imported text column). `wks.col1.subformat` picks the display pattern.
- **Date subformats** (value 2026-11-11 13:45:10 unless noted): 1 `11/11/2026` (month, day, year without leading zeros: 2026-02-05 shows `2/5/2026`), 2 `Wednesday, November 11, 2026`, 3 `Nov 11`, 4 `11/11`, 5 `11`, 6 `Wed`, 7 `W`, 8 `2026`, 9 `26`, 10 `11/11/2026 13:45`, 11 `11/11/2026 13:45:10`, 12 `261111`, 13 `261111 13:45`, 14 `261111 13:45:10`, 15 `261111 1345`, 16 `261111 134510`, 17 `Nov`, 18 `N`, 19 `Q4`, 20 `11-11-2026` (`2-5-2026` for February 5). Time of day is 24-hour in the date-time patterns.
- **Time subformats** (value 13:45:10 as a fraction of a day): 1 `13:45`, 2 `13`, 3 `13:45:10`, 4 `13:45:10.00`, 5 `01 PM`, 6 `01:45 PM`, 7 `45:10`, 8 `45:10.00`, 9 `1345`, 10 `134510`, 11 `13:45:10.000`, 12 `000` (**the elapsed days, not milliseconds**), 13 `000:13`, 14 `000:13:45`, 15 `000:13:45:10`, 16 `000:13:45:10.00`, 17 `000:13:45:10.000000`; 18 is the custom display. The Display list of the dialog names them `HH:mm`, `HH`, `HH:mm:ss`, `HH:mm:ss.##`, `hh pm`, `hh:mm pm`, `mm:ss`, `mm:ss.##`, `HHmm`, `HHmmss`, `HH:mm:ss.###`, `DDD`, `DDD:HH`, `DDD:HH:mm`, `DDD:HH:mm:ss`, `DDD:HH:mm:ss.##`, `DDD:HH:mm:ss.######`, Custom Display (measured 2026-11-13).
- **Display rounds to the last digit shown** (measured 2026-11-13 on Time and Date columns; the earlier note, that Origin truncates, was wrong): a time is rounded to the step of the pattern (whole seconds for every pattern without decimals, also `HH:mm` and `mm:ss`; hundredths, thousandths, microseconds for `.##`, `.###`, `.######`) and then cut into fields. 0.0004 days (34.56 s) is `00:00:35` as `HH:mm:ss`, `00:00:00` as `HH:mm` and `00:00:34.56` with hundredths; 0.00068981 days (59.6 s) is `00:01` as `HH:mm`; 0.000001 days (0.0864 s) is `00:00:00.09`; 0.99999999 days is `24:00:00`, `24:00`, `23:59:59.999` (milliseconds) and `000:24:00:00` (the hours do not wrap and the day count does not advance). In a Date column with a time the date comes from the whole part alone: 2461355.9999999 shows `11/11/2026 24:00:00`, and 2461355.5730440 shows `11/11/2026 13:45:11`. A missing cell shows `--`.
- **Time columns, hours, sign and elapsed days** (measured 2026-11-13, `wks.col1.format` 3). While the number is below 240 days (239.9999 gives `5759:59:51`; 240 gives `00:00:00`) the patterns with `HH` count **all** the hours: 1.0625 days is `25:30` as `HH:mm`, 2.5 is `60:00:00`, 100.5 is `2412:00:00`, `2530` as `HHmm`; from 240 days on, only the time of day is shown (1000.5 and 2461355.5 are `12:00:00`). The 12-hour patterns and the minute patterns wrap (1.0625 is `01 AM` and, as `mm:ss`, `30:00`). The `DDD` patterns count the whole days at any size (2461355.5 is `2461355:12` as `DDD:HH`; 1.0625 is `001:01`); the hours there reach 24 but the days do not carry. **A negative number is written like its magnitude behind a minus sign**: -0.0625 is `-01:30`, -1.0625 is `-25:30`, -1.0625 as `DDD:HH` is `-001:01`, -2.5 is `-60:00:00`, -0.5 as `hh pm` is `-12 PM`, -1000.5 is `-12:00:00`; the sign stays when the rest rounds to zero (-1E-9 is `-00:00:00`) and is missing only for 0.
- **Odd corner**: `date(1,1,1)` returned 2451910 (year 1 taken as 2001), so very old dates through that function are not a reliable reference.

### What Argos implements (crates/core/src/datetime.rs, format.rs)

- Cells stay `f64`. `NumberFormat` gained `Date(pattern)`, `Time(pattern)` and `DateTime(date pattern, time pattern)`; project files written before this change still load because the old variants are unchanged.
- Date patterns: `M/d/yyyy`, `M-d-yyyy`, `dd/MM/yyyy`, `dd-MM-yyyy`, `dd.MM.yyyy`, `yyyy-MM-dd`, `dd-MMM-yyyy`. Time patterns: `HH:mm`, `HH:mm:ss`, `HH:mm:ss.fff`. Added 2026-11-13 (column-formats): the other measured date subformats as patterns (`dddd, MMMM d, yyyy`, `MMM d`, `M/d`, `d`, `ddd`, weekday letter, `yyyy`, `yy`, `yyMMdd`, `MMM`, month letter, quarter `Q4`; 19 in all, Origin's list has 20 and its date-time subformats 10-16 are covered by Date and time) and the 17 measured time subformats as `TimePattern`s in the order and with the labels of Origin's list (`HH:mm` ... `DDD:HH:mm:ss.######`; the pattern that an earlier build called `fff` and showed as milliseconds is Origin's `DDD`, project files that hold it as `millis` still load). `format_time` (`crates/core/src/datetime.rs`) rounds to the step of the pattern, counts the hours below 240 days and writes the minus sign as measured above; each rule has a test with the measured text.
- Display types in Column Properties: Numeric, Text, Text & Numeric, Time, Date, Month, Day of Week (and Argos's Date and time). `NumberFormat::Month(style)` and `Weekday(style)` show a number as a name. **Measured in Origin (2026-11-13, `wks.col1.format` 5 and 6, `wks.col1.subformat` 1 to 3, text read with `cell(r,c)$`):**
  - Month: the whole part of the number counts (cut toward zero: 1.5 and 6.9 are January and June), 1 is January and 12 is December, and the cycle repeats (13 is January, 100 and 1E6 and 1E9 are April, 2147483647 is July). 0, 0.5, every negative number, and anything from 2147483648 up show an empty cell.
  - Day of Week: the whole part counts, **0 and 7 are Sunday, 1 is Monday, 2 Tuesday, up to 6 Saturday**, repeating every 7 (8 is Monday, 14 Sunday, 100 Tuesday, 1E6 Monday). This is not the numbering of the calendar weekday (the date 2461355 would be a Monday here, though 2026-11-11 is a Wednesday): the column only reads the number. -0.5 and -0.9999 cut to 0 and show Sunday; -1 and below, and 2147483648 and up, show an empty cell. (The earlier Argos rule, 1 = Sunday, was wrong.)
  - Name styles: `subformat` 1 = abbreviation (`Jan`, `Mon`), 2 = full name (`January`, `Monday`), 3 = first letter (`J`, `M`, so Tuesday and Thursday both give `T`). The Display list of the Column Properties dialog is the three samples of the style, not words: for Month `Jan | January | J`, for Day of Week `Mon | Monday | M`; the first is the default.
  - The Format list of the dialog holds, in this order, Numeric, Text, Time, Date, Month, Day of Week, Text & Numeric; the Plot Designation list X, Y, Z, X Error, Y Error, Label, Disregard, Group, Subject.
  Argos shows the same samples in the Display list (`NameStyle::sample`).
- Numeric display in Column Properties (measured in Origin 2026-11-13; `wks.col1.subformat`, `wks.col1.digitMode`, `wks.col1.digits`, text read with `cell(r,c)$`, and the dialog's combo boxes read item by item). The **Display** list is `Decimal:1000` (plain, `subformat` 1), `Scientific:1E3` (2), `Engineering:1K` (3), `Decimal:1,000` (thousands separators, 4) and Custom; the **Digits** list is `Default Decimal Digits`, `Set Decimal Places=` and `Significant Digits=` (`digitMode` 0, 1, 2). So the name `Decimal:1000` is the plain display and the comma form is `Decimal:1,000` (Argos had them the other way round). The digits apply to every display:
  - **Engineering** has no exponent form with a capital E. The mantissa runs from 1 up to 1000 and the exponent is a multiple of 3, written as an SI letter: `a` 1E-18, `f`, `p`, `n`, `µ` (micro sign, U+00B5), `m`, none, `k`, `M`, `G`, `T`, `P`, `E` 1E18. There is no `y`, `z`, `Z` or `Y`. Outside that range the exponent is written in **lower case, without plus, in steps of 3**: 1.5E-19 shows `150.0e-21` (one digit), 1.5E-24 `1.5e-24`, 1.5E21 `1.5e21`, 1.5E24 `1.5e24`, 1.5E25 `15.0e24`, 1.5E30 `1.5e30`. Negative numbers: `-15.0k`.
  - **Set Decimal Places=** n: n digits after the point of the mantissa, zeros kept (15000 with 1 is `15.0k`, 0.0025 with 2 is `2.50m`, 47 with 1 is `47.0`, 0 with 1 is `0.0`; with 0 digits 0.0025 is `3m`). Ties round up (2.5 gives 3, 12.5 gives 13), unlike C's printf.
  - **Default Decimal Digits**: 5 digits after the point, trailing zeros dropped: 15000 is `15k`, 0.0025 `2.5m`, 1234567 `1.23457M`, 12345.678 `12.34568k`, 0.1 `100m`, 0 `0`.
  - **Significant Digits=** n counts the digits of the mantissa: 15000 with 3 is `15.0k`, 1234567 `1.23M`, 12345.678 with 2 is `12k`. When the integer part of the mantissa has more digits than n, the text becomes `1.2E+02` (capital E, sign, two exponent digits; 123456789012 with 2 is `1.2E+02G`, 15 with 1 is `2E+01`, 999.9 with 2 is `1.0E+03`), except that a power of ten with exactly one digit too many stays plain (100 with 2 digits is `100`, 10 with 1 is `10`; 110 and 101 with 2 digits give `1.1E+02` and `1.0E+02`); 999.9 with 3 digits is `1000`.
  - The letter is chosen from the value rounded to about six significant digits and the mantissa is not corrected afterwards: 999.96 with 1 decimal is `1000.0` (not `1.0k`), 999999 with 1 decimal is `1000.0k`, 0.99999 is `1000.0m`, but 999999.5 and 999999.96 are `1.0M` (7 digits or more round up to the next letter). Two edge cases of this are not matched exactly: 9.99999E-19 shows `1.0a` and an Engineering value just below 1E6 with significant digits shows `1.000M` (one digit more than the others).
  - The "Significant Digits=" mode of a plain Decimal:1000 column shows the same text without the letters (15 with 3 is `15.0`, 1100 with 3 is `1.10E+03`, 1000 with 3 is `1000`); Since T314 Argos's `Significant` display follows it (see the next point).
  - **Measured again on a wider list (T314, Origin 2016, 2026-11-21, `re-workspace/scratch/t314`)**: plain
    display with Significant Digits= n: with `e` the exponent of the value, plain text with `n - 1 - e`
    decimals and zeros kept while `-3 <= e < n` (15 with 3 is `15.0`, 0.00123 with 3 `0.00123`, 0.0999 with
    1 `0.10`, 9.99 with 2 `10.0`); a power of ten with `e == n` stays plain (100 with 2, 10 with 1, 1000 with
    3); otherwise Scientific with n significant digits (`1.10E+03`, `1.2E+02`, `1.23E-04` for 0.000123,
    `1E-05`); 0 is `0`, `0.0`, `0.00` by n. Scientific with Set Decimal Places= d: the mantissa with d
    decimals and `E`, a sign and at least two exponent digits (`1.25E+02`, `5.0E-01`, `0E+00`,
    `1.0E+03` for 999 with 1); with Significant Digits= n it equals d = n - 1; with Default Decimal
    Digits up to 6 significant digits with trailing zeros dropped (`1E+02`, `1.2345E+04`, `3.14159E+00`).
    Rounding (measured again on 2026-12-08 with 45 near-tie values, `re-workspace/scratch/sig-round`, local
    only) is that of the C runtime: the value is first rounded to **17 significant digits**, then that decimal
    is rounded with ties away from zero. So 125 with 2 digits is `1.3E+02`, 12.5 is `13`, 1.5 with 1 is `2`;
    0.95 with 1 is `0.9`, 8.45 with 2 `8.4`, 2.675 with 3 `2.67` and 2.5E-7 `2E-07` (their 17-digit forms are
    below the tie); but 0.995 with 2 is `1.00`, 1.45 with 2 `1.5` and 0.9995 with 3 `1.000` (0.99499999999999999556
    is 0.99500000000000000 at 17 digits). Scientific with Set Decimal Places follows the same rule (2.675 with 2
    decimals `2.67E+00`, 1.005 `1.00E+00`). **Set Decimal Places** on the plain display rounds differently: ties up
    on the shortest decimal that gives the double back, so 2.675 with 2 decimals is `2.68`, 0.125 `0.13`, 1.005
    `1.01`, 0.95 with 1 `1.0`, while 2.6749999999999994 is `2.67` and 0.12499999999999999 `0.12`. Argos's
    `NumberFormat::Significant` and `Scientific` (`format_significant`, `format_scientific`) and `Decimal` /
    `DecimalGrouped` (`fixed_shortest_half_up`) copy both rules. **Engineering** (measured 2026-12-08 with 42
    cases) divides the value by the letter's power of ten and rounds that double the same two ways: Set Decimal
    Places its shortest decimal (2675 with 2 decimals `2.68k`, 1.005 `1.01`, 0.95 `950.00m`), Significant Digits its
    17-digit value (1.45 with 2 digits `1.5`, 0.995 `1.0E+03m`, but 2675 with 3 digits `2.67k` because 2675 / 1000 is
    2.6749999999999998 at 17 digits, and 0.95 with 2 digits `9.5E+02m` from 949.99999999999989).
    Scientific with Default Decimal Digits is `NumberFormat::ScientificAuto` (T317), "Scientific (default digits)"
    in Column Properties.
  Argos: `NumberFormat::EngineeringSi(d)` (and the older `Engineering(d)`, which now means the same), `EngineeringSig(n)` and `EngineeringAuto`; the Display list of Argos's dialog folds Origin's two lists into one. The scaling power of ten is parsed from its decimal representation, rather than computed with `powi`, so a value such as `1e-24` normalizes to exactly `1` and keeps the requested significant digits (`1e-24` with one digit, `1.0e-24` with two).
- Switching Format between Numeric, Text and Text & Numeric converts the cells (`Column::convert_storage`): numbers become the text they show, text is read as numbers where it can be.
- Column short name (measured in Origin 2026-11-13, Column Properties box and `wks.col1.name$` alike): at most 18 characters, a longer name is **cut to 18 without a message** (`abcdefghijklmnopqrstuvwxyz` becomes `abcdefghijklmnopqr`); letters, digits and dots stay and every other character (space, underscore, hyphen, slash, brackets, `%`, `#`, `$`, `@`, `*`, `,`, `:`) is dropped (`a b_c-d.e` becomes `abcd.e`); a first digit is allowed; a name that another column of the sheet has (any case) is refused and the column keeps its name. Argos: `column::clean_short_name`, used by the Column Properties dialog (it shows the cleaned name, and still says so when the name is empty or taken). The importer's rules for header cells are in import-ascii.md section 3. Book short names (measured in Origin 2016 on 2026-11-15 with `win -r`, `re-workspace/scratch/bookname`): only ASCII
letters and digits stay (space, `_`, `-`, `.`, `/`, `#`, brackets are dropped, so `a.b` becomes `ab`, unlike a column
name), a name that is then empty or starts with a digit gets an `A` in front (`1abc` becomes `A1abc`, `___` becomes
`A`), and the result is cut to 13 characters without a message (`12345678901234` becomes `A123456789012`). A name
another window has brings up a message (not measured further). Argos: `project::clean_window_name` and
`Project::rename_window` (refuses a name in use, any case, and changes `[Old]` in column formulas to the new name),
used by the Short Name field of the window's Properties (rename) window. Graph windows have their own rule (measured
with `win -r` in Origin 2016 on 2026-12-02, `re-workspace/scratch/graph-names`, local only): letters, digits, `_` and
`-` stay and every other character is dropped (`a.b`, `a#b`, `a(b)`, `a+b` give `ab`, `my graph` gives `mygraph`), a
leading digit stays (`1abc`), and the result is cut to 24 characters without a message. Argos:
`project::clean_graph_name`, used for a graph's rename and Batch Plotting's graph names. A graph name with nothing
left (`###`) becomes `A` in Origin's `win -r` (measured T725), and in Argos's rename; Batch Plotting falls back to
`Graph` (Argos's rule). Renaming a window to a name another window has opens a dialog in Origin (the script stops there).
- `.opj` writer: display formats are not stored (it counts them in `formats_dropped`); the new formats are kept only in the `.opj.argos` companion / project file.
- The calendar is the proleptic Gregorian one; no time zone, no leap seconds. Display rounds to the millisecond and then truncates to the unit shown, like Origin.
- Typing a date or time into a date column sets the number; the formula engine sees plain numbers, so `col(A) - col(A)[1]` gives days (times 1440 for minutes). Origin's `date()` and `time()` functions are not in the expression language yet.
- A date column as X gives date tick labels (see `docs/spec/graphing.md` for ticks): steps are round times (1 to 30 s, 1 to 30 min, 1 to 12 h, 1 to 7 days, then 1-2-5 days); a step of a day or more shows the date, a shorter one the time of day, with the date added when the axis crosses midnight. A column in a custom date or time format follows the same rule (T810, expression-language.md "Custom numeric formats"). Calendar months and years are not tick steps yet.

## 7. Internal data types (numeric columns) (P1)

| Code (`-fi` / numerictype) | Name | Bytes | Range / notes |
|---|---|---|---|
| 1 | double | 8 | about +-1.7e308, 15 digits; the only type that supports missing values; DEFAULT |
| 2 | real | 4 | +-3.4e38, 7 digits |
| 3 | short | 2 | -32768..32767 |
| 4 | long | 4 | -2147483648..2147483647 |
| 5 | char | 1 | -128..127 |
| 6 | byte | 1 | 0..255 |
| 7 | ushort | 2 | 0..65535 |
| 8 | ulong | 4 | 0..4294967295 |
| 9 | complex | 16 | two doubles |

[W] colproperties-dialog and number-in-origin. Recommendation: implement double (and text) first; others read-only/convert on load.

## 8. Missing values (P0)

- Reserved double -1.23456789E-300 means "missing". Arithmetic with it gives missing. Shown as "--" in the sheet (system variable @JM=2 shows blank instead). [W]
- Sources of a missing value: function NA(); division by zero in an expression; text typed into a numeric column. Skipped or cleared cells are left blank (empty) rather than filled with the missing value in current versions (system variable @CDB). [W]
- In the formula language the literal `1/0` evaluates to missing; the shipped example `col(A)==1/0 ? mean(col(A)) : col(A)` replaces missing values with the column mean. [F] `mformula.txt`-neighbour file `formula.txt`.
- Export option writes missing as "--" by default (expASC `missing`=1). [F]
- Rust: represent as NaN-or-sentinel internally; recommend `Option<f64>` / NaN and map the sentinel on file load. **[I]**

## 9. Range and reference notation (P0/P1)

| Form | Meaning | Source |
|---|---|---|
| `[BookName]SheetName!CellRange` | general data range; BookName is short or long name; if several columns share a long name the leftmost is used | [W] wkscol-cellrange-names |
| `[Book1]Sheet1!Col(A)` | whole column A by short name | [W] |
| `[Book1]Sheet1!Col("Potential")` | by long name | [W] |
| `Col(A)`, `col(1)`, `wcol(n)` | in a formula: column by name or by index; `wcol(n)` refers to the n-th column of the sheet (also the current one in Set Values `wcol(j)`) | [W] |
| `col(A)[i]` | the value at row i (i = current row index, 1-based) | [W][F] |
| `col(A)[3:10]`, `col(A)[i-3:i+4]` | subrange of rows | [F] `formula.txt` (moving SD example) |
| `cell(r,c)` | one cell by row and column number | [F] mformula.txt (matrix version `cell(i,j)`) |
| `col(A)$` | the text version of a column (string) | [F] |
| `col(A)[L]$`, `col(A)[C]$`, `col(1)[U]$` | label-row text of a column | [W] |
| `x`, `y` in column formulas | shorthand for the column's X and own values (Fill-from-X examples) | [F] |
| `This`, `This_n` | current column; n-th cell (only with spreadsheet cell notation on) | [W] |
| `i` | current row index; `j` current column index; `pi` the constant | [W] |
| `Book1_A` style | legacy notation; avoid | [I] |

Ranges may be several columns `(1,3,4)` or `Col(2):Col(4)`. [W]

## 10. Set Column Values (P0)

Dialog behavior [W wks-setcolval-menuopt-dialog, from-set-vals-dialog; F formula.txt]:

| Control | Meaning | Default |
|---|---|---|
| Row (i) From / To | rows written. If a part of a column was selected when opened, the range is pre-filled; whole column = auto (all rows, including later appended ones). Editing the formula in the F(x) row resets the range to the full column. | auto (full column) |
| Col (j) From / To | only when several columns are set together | |
| Column Formula | one single-line expression producing the value of each row; may use functions, conditional operator, variables | |
| Before Formula Scripts | multi-line script run once before the expression; used to define variables (e.g. read a scalar into a double, compute statistics) that the expression then uses. Cell notation `This_n` is not allowed here. | empty |
| Recalculate | None (compute once, no link), Auto (re-run when input columns change), Manual (user triggers re-run). Auto/Manual show a lock icon on the column: green = up to date, yellow = update pending, red = broken. | dialog opens on Manual by default (FAQ), system variables can change it |
| Apply / OK | run, keep dialog open / run and close | |
| Keep Text | keep text in the target rather than converting to missing during calc | off |
| Formula Text | custom display text in the F(x) cell instead of the formula | |
| Variables v1-v4 | four numbers stored in the sheet, usable as `page.info.SYSTEM.FORMULA.V1` | |

Rules:
- Evaluation is row by row, with `i` going over the row range; the expression is vectorised: `col(A)*2` means for every row. A formula that returns a whole dataset (see "dataset" functions) fills the column in one go.
- If the formula references the column being set, Auto/Manual recalculation reverts to None. [W]
- Missing in, missing out. Text in a numeric operation counts as missing (Text & Numeric format). [W]
- Whole-column functions (`mean`, `total`, `max`, `stddev`, `min`, `count`, `median`) return a scalar that is then broadcast to every row.
- Before-script uses LabTalk (variables, `range` definitions, X-function calls); the Rust app can offer a simple variable-assignment list instead (P1).
- Recalculation behaviour, measured in Origin and as built in Argos, is in section 10a.
- Saved formulas can be stored/loaded by name; there is a shipped list of examples (`formula.txt`: power operator, conditional operator `?:`, string concatenation `+`, `%()` substitution, user function definitions, moving subranges, 3-sigma band masks). [F]

Example formulas relevant to the owner: `col(B)/0.0707` (current density with area), `col(B)-mean(col(B)[1:10])`, `col(A)*1000` (V to mV), `i` (row index), `(i-1)*0.01` (time from sampling).

## 10a. Recalculating column formulas (P0)

What Origin does, from its documentation and from black-box runs (a hidden Origin driven through `tools/origin-ref/`, LabTalk `csetvalue col:=col(B) formula:="col(A)*10" recalculate:=1`, where 0 is None, 1 is Auto and 2 is Manual; the probe scripts were throw-away and are not kept):

- **[M] Formula text.** The formula of a column reads back as `wks.col2.formula$`. The mode could not be read back through any property name we tried, so the mode itself is taken from the documentation (section 10).
- **[M] Auto follows its source.** After the whole source column was assigned (`col(A) = {5,6,7,8}`) the Auto column had the new values, but only after a short pause: Origin recalculates on its idle loop, not inside the assignment. The test runs showed the old value right after the assignment and the new one about a second later.
- **[?] Sources that shrink (Argos's choice; a script cannot settle it).** An Auto or Manual formula without a row range covers the whole column, so when its sources get shorter (a shorter re-import) the result is cut to the same length, and when every source is empty the result is emptied. A formula with an explicit row range leaves the rows outside it alone. Tried in Origin 2016 (T702, 2026-12-13, `re-workspace/scratch/t701`, with pauses and `doc -uw` after each step): none of the script ways to shorten a source triggers Auto. `col(A)={7,8}` and `col(A)=data(1,3)` write only their rows and leave the rest of A, and the Auto column keeps its old values; `col(A)=col(A)*1` does not recalculate either. `impasc` of a shorter file into the same sheet replaced A and B with 2 rows and left the Auto column C at its 5 old values, without recalculating it. `mark -d col(A) -b 3 -e 5` deletes those rows from every column of the sheet, the formula column included, and deleting all rows that way leaves only the formula column, with its old values. So the rule after a real recalculation stays unmeasured; the window's own re-import and Recalculate are the cases to try by hand.
- **[M] Chain A to B to C.** With B = col(A)*10 (Auto) and C = col(B)+1 (Auto), changing A updated B and then C (B was 60 and C was 61 after A[2] became 6). Dependency order, not column order, decides.
- **[M] Manual does not follow.** A Manual column kept its old values after the source changed, and a None column also kept them. Writing the formula again with `csetvalue` is what updates it from a script; we found no script command that only recalculates, and no script access to the pending (yellow) state. The pending mark and the Recalculate command come from the documentation (green: up to date, yellow: update pending, red: broken).
- **[M] Hand edits.** In a column set to Auto or Manual, assigning a value to a cell from a script was ignored (the cell kept the formula result); in a None column the assignment was kept. This matches the lock icon: a column with a recalculating formula is protected. In Argos the grid does not open an editor on such a column and the action says why.
- **[M] Cell assignment from a script did not trigger Auto** in our runs (`col(A)[2] = 20`), while a whole-column assignment did. Edits in the worksheet window are the documented case for Auto; we could not drive those from a script, so Argos recalculates after every kind of change.
- **[M] Renaming a source column** left the formula text of the dependent column unchanged (`col(A)*10` stayed). Whether it then keeps working could not be settled from the script, so Argos's rule below is our choice.
- **[W] A formula that reads its own column** reverts to None (section 10).
- **[?] Cycles (B reads C, C reads B) and deleting a source column** could not be reproduced by script in the time spent. Argos's rules below are our choice.

Argos's rules (the `RecalcMode` and `FormulaState` of a column; `Project::set_column_values_with`, `refresh_formulas`, `recalculate`, `recalculate_pending`, `recalculate_since`):

1. A formula column stores its formula, its mode (None, Auto, Manual) and its row range (a column set on "all rows" has none and follows the length of its inputs). Projects without these keys load as mode None. The CH Instruments importer's `col*1000` formulas stay None: they are one-time values.
2. Auto and Manual formulas read local columns or explicit cross-sheet/book references such as `[Book1]Sheet2!col(A)` and `2!wcol(1)` (expression-language.md, Cross-sheet and cross-book columns). Reads are matched by short name, quoted long name or column position within the selected sheet. Workbook short names (preferred), unique display titles and sheet names ignore ASCII case; sheet positions are 1-based. Ambiguous book titles are refused. This qualified formula syntax is Argos's extension of Origin's documented range notation; installed Origin 2016 requires range variables.
3. Every change made through a `Document` edit (cell edit, import, analysis result, delete or rename of a column, set column values) is followed, inside the same undo step, by a project-wide pass over Auto and Manual columns. Data, names, label metadata, display formats, parameter edits, masking or unmasking a cell and the Disable Masking switch invalidate readers when they change which cells of the column's data read as missing, not for a mask below the data or a switch in a project without masks (the two mask cases are T821; a mirror is such a reader). Columns an edit adds take the masking switch before anything is calculated from them. Structural edits re-resolve references and invalidate changed bindings; unrelated new books do not mark Manual formulas pending. Undo and redo restore whole snapshots, so remote sources and their dependents come back together.
4. The pass runs formula columns in dependency order across books and sheets. An Auto column runs when one of its inputs changed or was itself just recalculated; a Manual column is marked Pending instead and keeps its values. The Recalculate command runs one column now, then local and remote columns that read it.
5. Only the rows of the stored range are written (default: as many rows as the longest input). Rows outside it keep their values.
6. A formula that cannot run is marked Broken and keeps its old values: an input column was deleted or renamed, the formula text does not parse, the row limit is exceeded, or text sits outside the rows. It runs again on the next pass once the problem is gone (renaming the column back repairs it).
7. Setting a formula that would close a loop through other recalculating columns is refused with a message naming the chain (`B -> C -> B`) and changes nothing. A formula that reads its own column runs once and the column becomes mode None, as in Origin. A loop that arrives some other way (a project file edited by hand) marks the columns in it Broken.
8. Cells of an Auto or Manual column are locked against hand edits in the app; the model itself does not forbid writing the data (analysis may), and such a write is overwritten at the next recalculation of that column.
9. The worksheet header shows a small word for these columns: `auto` or `manual` (green) when current, `pending` (yellow), `broken` (red). Origin draws a lock icon in those colours; the words are a stand-in until the Origin-style grid exists. The Set Column Values window has a Recalculate choice (None, Auto, Manual; it opens on Manual for a column without a recalculating formula, as Origin does) and the column menu has Recalculate.
10. Speed: a cell edit with two chained Auto columns of 1,000,000 rows each took about 0.13 seconds in a debug build (including the undo bookkeeping), measured in `crates/core/tests/it/recalc.rs`.

Cross-sheet links and cycle checks, positional rebinding, removed sources, Undo/Redo and native/companion persistence have dedicated `cross_sheet_formulas` regressions. `.opj` recalculation records remain limited to same-sheet inputs; cross-sheet Auto/Manual mode survives in the companion, with the existing omission warning.

Not done: recalculation of analysis and fit results from their source, `Before Formula` scripts, and a command-line option for the mode (the CLI has no Set Column Values command).

## 11. Built-in functions usable in column formulas

Signature shorthand: `x` number or column, `v` vector (column), `s` string. Meanings paraphrased; names confirmed from [W] lt-supported-oc-functions, [F] formula.txt / condition.txt examples, otherwise the standard LabTalk function set from Origin documentation (not re-verified, mark **[I]**).

**Math (P0).** `abs(x)` absolute value; `sqrt(x)`; `exp(x)`; `ln(x)` natural log; `log(x)` base-10 log; `log10(x)` same; `pow(x,y)` and operator `^`; `int(x)` truncate to integer; `round(x,n)` round to n decimals; `ceil(x)`, `floor(x)`; `mod(x,y)` remainder (operator `%` in LabTalk is modulus too **[?]**); `sign(x)`; `max(a,b)`/`min(a,b)` of two numbers; `sum`, `fact(n)` factorial; `gamma(x)`; `erf(x)`; `asinh acosh atanh`; `degrees(a)`, `radians(a)`; `distance(x1,y1,x2,y2)`; `na()` missing value; `isna(x)` test for missing; constant `pi`.

**Trigonometric (P0).** `sin cos tan asin acos atan atan2(y,x) sinh cosh tanh` (radians; use `radians()` for degrees). **[I]**

**Statistics over a column (P0).** `mean(v)`, `total(v)` (sum), `min(v)`, `max(v)`, `stddev(v)` sample, `stddevp(v)` population, `sd(v)` **[I]**, `median(v[,interp])`, `count(v[,mode])` number of elements (modes: size / numeric / missing), `var(v)` **[I]**, `sem(v)` **[I]**, `rank`, `sum` with ranges such as `mean(col(A)[1:10])`. Also running/cumulative forms: `cumsum(v)`, `diff(v)` **[I]**, `smooth` and others are X-functions, not formula functions.

**Conditional and logical (P0).** `cond ? a : b` ternary; comparison `== != < > <= >=`; boolean `&& || !` and the words `and`, `or`, `not`; `if(c,a,b)` (older form **[?]**); `lookup(v, key)` style table functions P2. Division by zero `1/0` yields missing and is commonly used to produce a missing value. [F]

**String (P1).** `left(s,n) right(s,n) mid(s,start,len) len(s) upper(s) lower(s) trim(s,mode) find(s1,s2[,start])` (case-sensitive, 1-based position) `search(s1,s2[,start])` (case-insensitive) `compare(s1,s2[,case])` `exact(s1,s2)` `replace(s,pos,len,new)` `substitute(s,old,new[,n])` `char(code) code(s) format(x,fmt)`; concatenation `+`; `%()` text substitution evaluates a string; `col(A)$` gives a column as text. [W]

**Date and time (P1).** `now()` current date-time; `today()` current date; `year(d) month(d) day(d[,mode]) hour(d) minute(d) second(d) quarter(d)`; `weekday(d[,mode])` day of week number; `weeknum(d,opt)` week 1-53; `monthname(d,n)`; `yearname(d,n)`; date arithmetic is plain addition (1 = one day); `date(y,m,d)` and `time(h,m,s)` constructors **[I]**. Examples exist in `dateFilterCondition.txt` (this week, last month, quarter, between 9 and 18 hours). [F]

**Random numbers (P1).** `rnd()` uniform in [0,1); `grnd()` normal with mean 0 and sd 1; `rnd(seed)` seeding **[I]**. The Fill-column options remember mean/sigma for normal (default 0/1) and min/max for uniform (default 0/1) in Origin.ini `[FillColumn]`. [F]

**Row/index helpers (P0).** `i` row index; `x` the X value of the column; `col(A)[i-1]` neighbour (undefined row gives missing) **[I]**; `wcol(j)`; `ndata`/`dmin dmax` helpers for matrices. [F]

**Not in a formula but common column operations (X-functions, names only, from `X-Functions/Data Manipulation/Worksheet` [F]):** colcopy, colhide, colint, colmask, colmove, colreverse, colshowx, colsplit, colswap, filltext, wautofill, wcellmask, wclear, wcolwidth, wcopy, wdeldup, wdelrows, wextract, wjoinbycol, wmergexy, wproperties, wreducerows, wrcopy, wreplace, wsort, wsplit, wstackcol, wunstackcol, wtranspose, wxt, wpivot, merge_book, addsheet, newbook, newsheet; also `reduce_ex`, `xy_resample`, `vfind`, `vshift`, `copydata`, `rank`. Utilities: get_wks_sel, get_plot_sel.

Function list caveat: signatures for items marked [I] were not confirmed against the installed help; implement the confirmed ones first.

## 12. Data masking (P1)

Masking marks cells as excluded from plots and analysis without deleting them. Mask is a per-cell flag (a colour-gray display). Mask by selecting cells and "Mask", or by X-functions `colmask` / `wcellmask` over a range; formulas in "masked" examples select rows by condition. Masked cells remain in the column, are skipped by fits and statistics, and are still visible in the sheet. [W][F names]. Details (stored as a separate bit array; effect on exported data) **[?]**.

## 13. Sorting and filtering (P1)

- Sort: single column, several columns, a selected block, or the whole sheet; ascending or descending; the row relationship across columns is preserved. Nested (multi-key) sort: ordered list of columns, each with its own order. X-function `wsort` (`descending`, `bycol`, `nestcols`, `order` options). [W]
- Filter: a column-based data filter hides rows that fail a condition; types: numeric, text, date/time. Conditions are stored as small formula lists in `numFilterCondition.txt` (above average, below average, within 3-sigma band, within 95 percent interval) and `dateFilterCondition.txt` (this week, last month, quarter, specific month, weekday, hour range). Filters are re-run on demand (`wks.runfilter`). Hidden rows remain in the worksheet data. Plots ignore them by default. [F][W]
- Sheet/column properties that matter for round-tripping: column width, hidden columns, frozen header, `Spreadsheet cell notation` flag (auto short names), `Data protection` on import (read-only, sort-only). [W]

### 13.1 Measured with Origin (`wsort`, task T10)

Run through `tools/origin-ref/run-labtalk-lines.ps1` on a book whose first column holds 3, --, 1, 2, 1, 2, 1 (rows 1 to 7) next to a column of row labels, and on a text column with a, b, B, C and a gap.
`wsort bycol:=1 c1:=<column> descending:=0|1` sorts every column of the sheet by that column.

- A missing value (and the empty text) counts as the **smallest** value: first when ascending, last when descending.
- Text compares without regard to case ("b" and "B" are equal keys).
- The order of equal keys is **not stable** in Origin (ascending: keys 1 at rows 3, 5, 7 came out as rows 7, 3, 5; keys 2 kept their order); it cannot be copied, so Argos keeps equal keys in their order.
- `Project::sort_sheet`, `sort_range`, `sort_columns` and the nested sort (`Project::sort_nested`) follow this.

Selected-range behavior follows the published [Sorting Worksheet Data](https://docs.originlab.com/origin-help/wks-sort-data/) reference. Sort Range and Sort Columns > Ascending/Descending reorder the selected data together by its leftmost column. **Each Column Ascending/Descending** sorts each column independently. A rectangular cell selection or row-header selection limits the sorted rows; rows outside it and unselected columns keep their values. Selecting whole columns retains the full-column behavior. Label cells do not enable sorting of the data beneath them.

Sort Columns > Custom and the column-header context menu now open the existing nested-sort dialog, as do Sort Range and Sort Worksheet > Custom. Range/column Custom captures the selected row interval when opened; whole-sheet Custom still sorts the whole sheet. Core methods `sort_range_in_rows`, `sort_columns_in_rows`, and `sort_nested_in_rows` clamp intervals to the worksheet length and preserve masks with their cells; the original full-range API methods remain. Filters are reapplied after the final row order, and edits undo/redo as one step. Regression tests cover simple, independent and nested sorting, masks, untouched outside data, the new menu wiring, row-header selections, and preventing sorts from a label selection. This selection work is based on the public reference, not a new installed-Origin probe; the measured comparison/tie rules above remain unchanged. Custom categorical ordering (including first-appearance order) is not modeled.

### 13.1a Mask, measured with Origin (task T10)

`wcellmask irng:=<range>` masks the cells of a range. `stats` on a column with one of five cells masked reports n = 4 (the masked value is left out). In a graph (line + symbol, five points, the third masked, exported to PNG) the masked point stays plotted: its symbol is drawn **red**, and so are the two line segments that meet at it. Argos: `Column::mask` (a set of rows), Column > Mask > Apply / Remove / Swap on the selected cells; analysis, statistics and fits read `Column::numeric_unmasked`; the mask moves with its rows in sorts, inserts and deletes; the plot draws masked points red (`draw_masked`). Masking from the graph: Data > Mask Data Points (graphing.md 20, T48). The `.opj` reader and writer keep masks since 2026-11-15 (opj-format 3.2); the mask colour, Disable Masking and Hide Masked Points are not in the file (Origin keeps them as settings).

**Change Color, Disable Masking, Mask Cells by Condition (measured 2026-11-15, Origin 2016, `re-workspace/scratch/t10m`):**
- Column > Mask holds Apply, Remove, Swap, Change Color and Disable Masking; Mask Cells by Condition... is its own item
  after the Mask submenu. Change Color has no dialog: each use moves the mask colour, a global setting (`@MC`, 1 at
  first), to the next entry of the colour list and wraps after index 23 back to 1, so black (0) never comes up
  (Origin's own menu script). Exported graphs with `@MC` = 1, 2, 3, 4, 5 drew the masked symbol and its two segments
  red, green, blue, cyan and magenta: the indices of the colour list (graphing 1.5).
- Disable Masking is a global switch (`@MM`); the menu then reads Enable Masking. With it on, `stats` counts the masked
  cell (n 5 instead of 4) and the graph draws the masked point as an ordinary black point; the mask itself stays.
- Mask Cells by Condition... is `colmask` (inputs `irng`, `cond`, `nSD`, `val`, `abs`, `keep`). Dialog: Input,
  Condition (Outliers by Std. Deviation, >, >=, <, <=, =; the first by default), Multiple of SD (1 to 6, default 1),
  for the other conditions Value and Use Absolute Values to Test, and Keep Existing Mask (off). 46 runs on our data:
  the outlier test masks `|y - mean| > k s` with the sample standard deviation (divisor n - 1) of all the numbers
  (one set separates n - 1 from n; `>=` fits as well); `cond` 1 to 5 are the five comparisons in the dialog's order;
  with Use Absolute Values `|y|` is compared with `|value|` (`|y| > -1` leaves 0 and 1 unmasked); without Keep Existing
  Mask the column's old mask is replaced, with it the new cells are added.
Argos: `Project::mask_color` (saved with the project, Origin keeps it as a setting) and `cycle_mask_color`; Disable
Masking is one project switch (`Project::set_masking_disabled`) copied into every column after each edit, so columns
made later follow it (`Column::active_mask` is what analysis, plots, the categorical tools and conditional formatting
read); `sheetops::MaskCondition` and `Worksheet::mask_by_condition`.
- Masked cells in the worksheet (measured 2026-12-02, Origin 2016, `re-workspace/scratch/t10-mask-cells`, local only):
  the text of a masked cell, numbers and text alike, is drawn in the mask colour (pure red, 255 0 0, at first; pure
  green after one Change Color) on the cell's usual white background, with no fill. With Disable Masking the masked
  cells look like ordinary ones (black text) until masking is enabled again. Argos draws them the same way
  (`grid::set_mask_color`, from `Project::mask_color_rgb` every frame).
- Hide masked points (Origin's Mask toolbar switch `@MP`, measured 2026-11-15 with the same graph): the masked point
  and the two segments that meet at it disappear, leaving a gap as for a missing value; the axis range stayed as it
  was (the axes were not rescaled in that run). Argos: `Project::hide_masked`, Column > Mask > Hide Masked Points
  (Show Masked Points while on; Argos has no Mask toolbar, so the switch sits in this submenu); graphs treat hidden
  masked rows as missing values, analysis is unchanged. The worksheet shows a masked cell's text in the mask colour (see above).

### 13.2 Worksheet operations in Argos (T10)

- Edit > Insert and Delete (also the cell and row-number menus): with whole columns selected, Insert adds one new Y column before each selected column's block (as many as are selected) and Delete removes the columns; with rows or a block of cells selected, Insert adds blank cells above the selection and Delete removes the selected cells, moving the cells below, in the columns the selection covers (all columns for whole rows). Columns that recalculate from a formula are left alone. This follows how Origin documents the commands; the GUI result was not measured.
- Column > Move Columns (To First, Left, Right, To Last) keeps the selected columns in their order; Hide Selected / Unhide All set `Column::hidden`; the grid skips hidden columns and the cursor keys jump over them. Column Width (Column Properties, characters, default 8) is `Column::width`.
- Column > Reverse Order reverses each selected column on its own (`colreverse`). Worksheet > Sort Columns by Label orders the columns by Long Name, Units, Comments or Short Name.
- Column > Filter (Add or Remove Filter, Enable/Disable Filter, Reapply Filter): `Worksheet::filter` holds a condition in the column-formula language and the rows that passed when it was applied. The grid shows the rows that pass with their original row numbers. `Worksheet::values_of` supplies analysis and fits, representing masked cells and ignored rows as missing at their original positions. Sorts, row insertions and row deletions reapply the filter. Use Reapply Filter after editing a cell. The presets are above average, below average, within 3 sigma of the mean and not missing (`!isna(col)`: `col == col` would keep the gaps, a missing value equals itself). One filter per column, date/text filters and installed-Origin measurement of the filter itself remain open. The destructive Worksheet Query is a separate command. Missing values in a condition (both, and `filter_sheet`
  / `analyze filter --where`) follow Origin 2016's Worksheet Query, measured with `wxt` (T687, 2026-12-12,
  `re-workspace/scratch/t685` p6 and p7, A = 1, --, 3, 0, -1, 2 and B = 10..80, two rows longer): an ordered
  comparison with a missing operand is false, so `col(A)<2` keeps 3 rows, `col(A)>=0` 4, `col(B)>15 && col(A)>-5` 4
  (the gap and the rows past A's end are left out), while `col(A)<2 || col(B)>15` keeps all 8 and `col(A)==1/0` finds
  the gap and the two rows past A's end. A column formula compares a gap as -1.23456789e-300 instead (T685,
  expression-language 5); the row condition host asks for the query rule (`Host::query_comparisons`).
- Worksheet > Transpose, Stack Columns, Unstack Columns, Split Columns, Reduce Rows (`reshape.rs`, one window each) write a **new sheet** of the workbook, so the source stays and one undo removes the result. Measured with `wtranspose iw:=<range>`: three columns of two rows become two columns of three rows (new column j is old row j), the columns are named A, B, ... and the label rows (long name, unit) of the first columns stay in place; Origin's default output replaces the sheet, and `ow:=<new>` makes a new sheet named after the function. Argos always makes a new sheet. Stack (a `Source` text column and a `Value` column), Unstack (key column and value column, one column per key), Split (pieces of n rows) and Reduce (every n rows by average, sum, minimum, maximum, median or first) are Argos's reading of the Origin commands; their option names could not be found by scripting, so their exact output layout was not compared.
- Column > Set as Categorical (`Column::categorical`, a toggle) and the designations Group (G) and Subject (S) in Set As and Column Properties. Origin accepts the column type codes 7, 8 and 9 in `wks.colN.type` (set through scripting; which code is which was not read back as a name), so the codes of Group and Subject in a file are not known: the `.opj` writer stores them as unused and names them in the save warnings. Categorical columns are offered first as the key of Unstack Columns; no analysis tool reads Group or Subject yet.
- The `.opj` writer does not store hidden columns or column widths: `Writer::finish` names them in the save warnings, so the `.argos` companion keeps them.

### 13.2b Append Worksheet (T846)

- Worksheet > Append Worksheet... (`append_sheets.rs`, one window; `argos analyze append`; MCP `append_sheets`) makes one **new sheet** from several sheets of the project, in the order of the list, one undo step, the sources unchanged. The result goes into the workbook of the first sheet and is named `Append1`, `Append2`, ...
- By Column copies the columns after each other, with a `Source` label row (the identifier). By Row puts each sheet's block of rows below the longest column of the sheets before; End of Each Column (no identifier) puts each column's data after the end of the same column instead. A column ends at its last cell that holds something: padding after it is not a row.
- Identifier: None, Range (`[Book1]Sheet1`), Book Name, Sheet Name (default), Index (`start:increment`, one value per sheet) or Sheet Label (the long name, else the sheet name). By Row it is a column, last or first.
- Argos's choices, not measured: Match Columns by Name uses the long name (else the short name), upper and lower case alike, and a column of the same name twice in one sheet is matched in order; Common Columns Only keeps what all sheets have, by name (a repeated name counts in order), also By Column and without Match Columns by Name. By Column never merges by name. Labels, designation and number format come from the first sheet that has the column; the note of a number kind (times of day, elapsed times, dates) that differs from the first sheet names both sheets, and columns without numbers are not compared. Categorical, data range and sampling interval are copied By Column; By Row the first column's categorical is kept and a data range or sampling interval of a source is noted. Masked cells stay masked; rows hidden by a filter are taken; formulas are not copied. The Source column By Row is a label column; the first data column keeps its own designation.
- The window follows its chosen sheets by name: a sheet moved in the project keeps its place in the list, a renamed one keeps its position, a deleted one leaves the list and clears the picks. Its index text is read only for the Index identifier.
- The command line takes a project or a data file with several sheets (Excel), read with the default import settings; `--sheets` may be given several times, and a value may be a list with commas. A sheet name may hold a comma too: the whole value is tried first, then the commas are read in the one way that names only existing sheets; with two such ways the list is refused. A sheet whose name begins with a bracket is found before `[Book]Sheet` is read.
- Follows OriginLab's published help for Append Worksheet (not measured). Refusals are the same text in the window, the command line and MCP (`core` `append_sheets.rs`).

### 13.2a Plots follow worksheet filters (T10, 2026-11-14)

The published [Data Filter reference](https://docs.originlab.com/origin-help/wks-datafilter/)
says filter-hidden rows are excluded from plotting by default and that edited data requires
Reapply Filter. Argos now follows the stored filter for plotting as it already did for the
worksheet and analysis. This change uses the public reference, not a new installed-Origin probe.

`Project::plot_row_filters` collects active filters on a plot's X, Y and auxiliary source columns
from worksheets whose Ignore Hidden Rows setting is on. When sources span worksheets, Argos
requires a row to pass every collected filter.
That intersection is Origin's too (measured T724, Origin 2016: X from Sheet1 filtered by `col(A) > 2` (rows 3-6), Y from
Sheet2 filtered by `col(B) < 25` (rows 1-4); `plotxy` across the two sheets and `layer -a` gave X 12.75..14.25 and
Y 22.75..24.25, the scale of rows 3 and 4 alone).
`PlotData::rows` skips hidden rows without compacting or renumbering the underlying data. Lines
and filled areas join the remaining points, while real missing values still break them. Labels,
error bars and masks retain their original source-row references. Hidden masked cells disappear;
visible masked cells keep the existing red drawing. Automatic axis ranges and automatic stack
offsets ignore hidden values. Histogram, box and pie summaries use only visible source values;
stacked totals and bubble/color scales do likewise. Radar polygons close to the first visible
source point even when their first worksheet row is hidden. The Data Reader cannot pick or step
to filtered rows and stays within the plot's row range.

Disabling or removing a filter restores its source rows to the graph. Clearing Ignore Hidden Rows
in Worksheet Properties also restores those rows to the plot's input. These edits undo and redo
with the worksheet.
The same plot data feeds the graph window and image/vector figure exports. The `.opj` writer
still warns that it cannot store worksheet filters; the `.argos` companion retains them. Numeric data, formula evaluation, filter
persistence and the existing explicit Reapply behavior are unchanged. Argos still has one filter
per worksheet, lacks the Ignore Hidden Rows override, and retains original category tick/radar
spoke positions rather than compressing their labels. Date/text filters and independently hidden
rows remain separate work. Only the Data Reader was updated here; the graph gadgets followed in
T209 (2026-11-20): every gadget (Integrate, Rise Time, Intersect, Quick Peaks, Sigmoidal Fit, FFT,
Statistics, Quick Fit, Vertical Cursor, Differentiate, Interpolate, Cluster) reads only the plot's
rows inside its row range that pass its worksheet filters and are not masked in X or Y, joined in
order as the plot's line joins them, the rows the analysis tools (and the Integrate gadget's New
Output) read. The Data Reader keeps the worksheet's row numbers.

### 13.3 Cell selection and editing (owner-requested behavior, 2026-11-13)

A click in a yellow label cell selects only that label, outlined in black; only the grey
column-letter header selects the entire column. Labels have their own selection state, separate
from data ranges, so Copy/Cut/Paste/Clear on a label never change the data below it. Long Name,
Units, Comments and user-parameter cells accept typing or F2; Enter/Tab commit and move,
Shift reverses the direction, and Escape cancels. Arrow keys move between label cells; Down
after the last label enters data row 1. Formula labels continue to use Set Column Values.
Structural Insert/Delete and Mask are data-range operations, absent from the label-cell context menu.

The same grid handles newly created and imported workbooks, including initially empty cells.
Regression UI tests exercise both creation paths with mouse selection, typing, Enter/Tab,
clipboard operations, Delete and undo, and assert that editing labels leaves the data unchanged.
The cell editors retain Tab themselves so egui's widget-focus traversal cannot steal the grid's
focus after committing. Each new edit uses a fresh editor state with the cursor after the initial
typed text, including Unicode; stale cursor positions must not turn typing `a`, then `b`, into
`ba`. Navigation within an ongoing edit retains its normal cursor/selection state.
Filtered-table keyboard follow-up (2026-11-14): arrows, Home/End, Page Up/Down,
Enter/Tab and leaving an edit skip filter-hidden rows and hidden columns. Ctrl+Down/End
search within the target column's data before falling back to the current visible cell;
spare entry rows remain reachable. Enter/Tab and their Shift versions walk only visible
cells within a selected block, retaining source row numbers and wrapping in the existing
row/column order. Go to and leaving the last label row also land on visible cells. A filter
that hides the active cell moves it to a visible cell within the selection or to the next
visible entry row; an editor that becomes hidden is cancelled. New/imported-table UI
regressions verify movement, edit commits, block traversal and unchanged hidden values.
This is Argos keyboard consistency, not a new Origin shortcut/default measurement.

This selection behavior follows the owner's report, not a new measurement of Origin.

### 13.4 Clipboard text preservation (T07, 2026-11-14)

Worksheet Copy and Cut encode tab-separated fields. Text containing a comma, tab, line break,
carriage return or double quote is quoted, with embedded quotes doubled. This keeps a single
column's commas from becoming extra columns on Paste and preserves embedded whitespace instead
of replacing it with spaces. Copy including label rows uses the same field encoding; those rows
remain plain table rows when pasted into data cells. Direct label-cell copy/paste stays plain text.

Paste accepts tab-separated or comma-separated external text, choosing tabs outside quoted fields
first. Quoted single fields and multiline fields are supported; quotes within ordinary text or
without a complete quoted field stay literal. Core round-trip tests and UI tests on both new and imported tables cover
field boundaries, Unicode, Copy/Cut, Paste, and Undo/Redo. These are Argos data-preservation rules;
The Origin 2016 measurements and remaining transport differences are recorded below.

### 13.4a Origin 2016 clipboard defaults (T07 follow-up, 2026-11-14)

Measured through COM under `Global\ArgosOriginReference`, using synthetic columns and the real
Copy menu commands (57634, full precision 38798, including labels 38799, labels only 38801,
formula only 38800). Raw scripts, `.tsv` clipboard text and JSON are local-only in
`re-workspace/scratch/t07-origin-copy-defaults/`; `probe3.log` includes a formula created by
`csetvalue`, not merely assigned data. Only text owned by the temporary Origin process was
recorded. Clipboard data was retained in memory for restoration, and no project was saved.

- **Copy:** displayed digits. With default General and a Decimal column (`format=1`,
  `subformat=1`, `digitMode=1`, `digits=2`), 1.2345678901234567 copied as `1.23457` and
  2.345678901234567 as `2.35`. Numeric missing cells copied as `--`, while empty cells of a
  Text column copied as empty fields. Cell-range and whole-column copies produced the same text.
- **Full precision:** 15 significant digits, including `1.23456789012346`, `123456789.123457`,
  `1.23456789012346E-8` and `0.3` for the stored input 0.30000000000000004. Missing numeric
  values still copied as `--`. The existing export formatter matches these measured values.
- **Including labels:** Long Name, Units, Comments, **F(x)**, user parameters, then data. The
  F(x) row was present even when empty; with the real formula `i*2`, its fourth-row cell
  contained that formula. Parameters Temperature then Sample followed creation order. Label-only
  and formula-only menu commands independently confirmed those rows.
- **Transport:** tabs separate columns; CRLF separates rows; there is no final line terminator.
  A comma within a Text cell was unquoted. `@CWACC` and `@PLO` both started at 0 in this
  instance; changing `@PLO` to 1 did not change the tested 2016 output. No rule for other
  versions or configurations is inferred.

**Argos fixes:** Copy/Cut now represent stored missing Numeric and Text & Numeric cells with
`--` (empty text remains empty), and Copy including label rows retains the empty F(x) row.
Core Origin regressions and UI tests on both new/imported worksheets cover these changes and
numeric paste/Undo. Parameter rows retain Argos's displayed alphabetical order (the existing
model decision); missing cells beyond the stored column length retain their existing empty-field
behavior because that case was not measured independently.

**Transport:** Windows now has separate external text and private lossless data (13.4b).
Other platforms retain the existing lossless text fallback; parameter order and quoting remain
explicit differences. The published
[Origin precision reference](https://docs.originlab.com/quick-help/full-precision-copy/)
describes full-precision worksheet-to-worksheet copying even when external text uses displayed
digits. The current
[copying reference](https://docs.originlab.com/origin-help/copypaste-wks-data/)
describes a newer label-selection default, which is not substituted for the measured 2016 result.

**Empty cells of a Text & Numeric column (T825, Argos's choice; what Origin puts on the clipboard for them is not
measured).** A cell that the sheet shows blank is copied as an empty field, with and without full precision, internally
and for other programs; a missing number stays `--`. An empty (or blank) field pasted into a Text & Numeric column, new
or holding numbers, gives an empty cell, and `--` a missing number. In the lossless text an empty cell copied from a
single column is a quoted empty field, so that the paste does not lose it. A fill (the Fill commands, or Set Column Values on other
rows) that leaves such a cell alone keeps it empty. Text export is not changed: it follows the measured Export ASCII rule, where a missing or empty cell inside a
column is `--` unless "Missing values as --" is off (import-ascii.md); Excel export and printing leave the cell blank.

### 13.4b Windows worksheet clipboard formats (T07)

On Windows, worksheet Copy/Cut publish Unicode text using the current displayed number format;
Copy Full Precision publishes 15 significant digits. Both use tabs and CRLF without a final
newline. Copy including label rows uses displayed data and the rows measured above. Ctrl+Alt+C
and Ctrl+Shift+C keep their precision/label behavior when the native window bridge sends a Copy
event instead of a key event. Origin's `@CWACC` preference is not imported.

The same clipboard transaction publishes `OriginRust.Argos.Worksheet.v1`, a private lossless
table. A receiving Argos instance reads both forms under one clipboard lock, verifies that the
private external text exactly matches the actual Unicode clipboard contents, and uses the full
data for worksheet paste. The incoming paste event may contain the raw text or the window
bridge's one-pass CRLF-to-LF normalization. Literal CR-CR-LF sequences and final-newline differences
are preserved/checked. A changed clipboard, absent/private-invalid data or an external text-only
copy uses the incoming text. The format is independent of project/column identifiers and remains
readable after the writing process exits. Label-cell and text-editor copies remain plain text.

The private bytes are `ARGOSWK1`, two little-endian u64 UTF-8 byte lengths (external then full
table), and those UTF-8 strings. Length arithmetic, version and UTF-8 are checked; padding after
the declared data is ignored. The total private payload is capped at 128 MiB. If native writing
or payload allocation fails, or on non-Windows systems, Copy keeps the existing lossless text
fallback. Graph Copy Page continues using its bitmap/metafile adapter.

An empty external text cell uses one LF so that the window bridge emits a paste event; its
private data contains an explicitly quoted empty cell, so pasting clears a destination cell.
Trailing empty single-column text rows are likewise quoted internally. Copy remains a read-only
project action; paste and cut retain their existing Undo/Redo boundaries.

Validation: Origin fixtures cover displayed and 15-digit text; core tests cover empty text rows;
pure payload tests cover versions, lengths, Unicode and event normalization; UI tests cover both
new/imported tables, exact numeric bits, modifiers, labels, empty cells, Cut/Paste and Undo.
The manual example `cargo run -p argos-app --example worksheet_clipboard_probe` verifies the real
Windows formats. A second `read` process recovered exact data after the writer exited, and an
`external` process verified that replacing the clipboard with the same Unicode-only text removes
the private data. The local scratch wrapper preserved/restored the prior clipboard data object.

Remaining differences: other platforms use the fallback; quoting protects separators rather than
matching Origin's unquoted commas; parameter rows follow the current alphabetical display order;
number display details remain those of the column formatter. Formatted/OLE tables, links and
automatic label detection on paste are separate features.

### 13.4c Edit > Copy variants (T88, measured 2026-11-16, Origin 2016)

The workbook's Edit > Copy submenu (Origin 2016: Copy Ctrl+C, Copy (full precision) Ctrl+Alt+C, Copy
(including label rows) Ctrl+Shift+C, Copy (formula) Ctrl+J, Copy (label rows) Ctrl+Shift+J, Copy (formula
and label rows) Ctrl+Alt+J, Copy All Ctrl+Shift+A). Measured by pressing the keys with whole columns
selected and reading the clipboard (`tools/origin-ref/origin-dialog.ps1 -NoDialog` with `@KEY` and
`@CLIP`, `re-workspace/scratch/t88`, local only; fixture in `crates/core/src/clipboard.rs`). Columns B
(Long Name Bee, Units mA, Comments note, no formula; 10 20 30) and C (Long Name Double, F(x) `col(B)*2`;
20 40 60); rows end in CRLF, no line break after the last:

| Item | Text | Argos |
|---|---|---|
| Copy (formula) | a tab, then `col(B)*2` (the F(x)= row) | `CopyPart::Formula` |
| Copy (label rows) | Long Name, Units, Comments, then F(x)= | `CopyPart::LabelRows` (then the user parameter rows) |
| Copy (formula and label rows) | F(x)= first, then Long Name, Units, Comments | `CopyPart::FormulaAndLabels` |
| Copy All | F(x)=, Long Name, Units, Comments, then the values | `CopyPart::All` (of the selected columns) |
| Copy (including label rows) | Long Name, Units, Comments, F(x)=, then the values | unchanged (13.4) |

- With a block of cells selected, Origin greys the four (and Copy (including label rows)); with whole
  columns they are enabled. Argos refuses the four unless whole columns or the whole sheet are selected
  ("Select whole columns first"); Copy including label rows stays enabled for a block, as before.
- Keys: Ctrl+J is Copy formula in a workbook and Copy Page in a graph (the key goes to the command that can
  run, as Ctrl+G); Ctrl+Alt+J and Ctrl+Shift+A as Origin. Ctrl+Shift+J stays View > Full Screen in Argos,
  so Copy label rows has no key (which one Origin runs in a workbook was not checked).
- Where the user parameter rows go in Origin's text was not measured (Argos puts them after the other
  label rows, as Copy including label rows does).

## 13b. Cell formats (T59)

A cell format also holds, each optional and saved only when set, `read_only` (typing and the cell editor skip the cell; Delete, Paste and scripts do not), `ellipsis` (None, Dots, Hashes; unset is Hashes) and `number` (a `NumberFormat` over the column's for numeric cells outside date, time, month and weekday columns). They merge, clear and persist like the other properties (measured rules: GUI 3, T59).

Manual formatting of data cells and label cells: bold, italic, underline, strikeout, font, size, text colour,
fill colour, horizontal alignment and vertical alignment (Top or Middle; T826) (`crates/core/src/cellformat.rs`,
`Worksheet.cell_formats`).
Basic worksheet toolbar/font/row-growth behaviour was measured in Origin 2016 on Windows
(2026-11-15, GUI 3 Cell formatting). The model rules, dialog scope, conditional precedence and
`.opj` storage below remain Argos's choices unless explicitly stated otherwise.

- **Storage.** An ordered list of ranges. A range is column ids plus either a data-row span
  (first row, optional last row; no last row runs to the end of the data and beyond) or label rows
  (long name, units, comments, F(x)=, a parameter), and a style whose unset properties change
  nothing. Whole-column formatting has no row span: one record however many rows. Empty lists are
  not saved; old files load without formats.
- **Overlap.** Later ranges win property by property. A transparent colour means "no fill" or
  "default text colour", an empty font name "default font", size 0 "default size" and alignment
  Auto "left for text, right for numbers"; each lets a later range undo an earlier one.
- **Conditional fill.** Matched conditional fill takes priority over manual fill, as documented in
  Origin's [Basic Operations on Worksheet](https://docs.originlab.com/origin-help/basic-operations-on-wks/)
  (checked 2026-12-07; GUI 3). Both application orders use the same existing resolver. Conditional
  evaluation leaves the manual ranges intact, so losing the match or removing the rule reveals the
  manual fill. Grid, print/image and Excel snapshots share this resolution. Text-colour priority and
  Native2016 precedence remain unmeasured; no banded-row or rule-overlap parity is established here.
- **Applying.** Appends a range, merging into the last one when it has the same target, or the
  same style on the same rows of other columns or on touching row spans of the same columns.
  Earlier ranges wholly inside the new one lose the properties it sets.
- **Clear Formats** cuts ranges over the selected cells (data cells and label cells are separate
  targets). Selections: a block that runs to the last data row is open-ended; columns, rows and
  the whole sheet are cells of those columns/rows; a row filter does not matter (hidden rows in
  the span are formatted too).
- **Toolbar/keys.** Underline and fill use the existing range fields. Origin 2016 measurements
  (GUI 3, 2026-11-16) confirm per-cell U and Ctrl+B/I/U, Fill Color/None, and data-only whole-column
  underline distinct from label underline. Argos uses one Undo per key or palette change, leaves
  source columns/formulas alone and rejects stale requests and effective no-ops.
- **Custom toolbar colours.** Worksheet text/fill Custom... accepts opaque RGB bytes, with a
  preview and explicit OK/Enter or Cancel/Escape. GUI 3 records the native chooser and target
  measurements. This one-off dialog starts at the current manual colour (white for no fill),
  an Argos policy; drafts do not mutate the project. Existing range/request fields preserve
  independent labels/data, compact whole columns, other styles and `.argos`/companion saves.
  Stale selection/generation/revision and effective no-ops create no history entry.
- **Reusable custom wells.** The toolbar's numeric text/fill chooser and Format Cells
  share the graph/editor profile pool (graphing7.12; GUI3). Add saves only a present
  opaque draft colour; a stored choice seeds the numeric toolbar draft or optional
  dialog colour. Existing OK/Apply commits formats; Cancel discards uncommitted
  changes while retaining preferences. Removing a well changes no draft or applied
  format. Existing range/label/whole-column/history/stale and save/export paths
  remain unchanged. This is a documented reusable-chooser contract with explicit
  Argos menu/profile policies, not a new Native2016 measurement. No model fields
  or project palette are added; unused wells stay profile-only.
- **Classic presets.** The worksheet Font Color and Fill Color menus include all 24 native
  Classic RGB colours (GUI 3, measurements 2026-11-16). The additional 16 names are grouped in a
  submenu, an Argos UI choice. They reuse the same captured range changes and persistence as
  basic/custom colours, including stale-target rejection and independent data/label styles.
- **Dialog scope.** Set Data Style > More... reuses the selected-range Format Cells window.
  Origin 2016 has no Default data-style command; Rich Text/Wrap Text/Float are separate
  switches of the cell format (T208, T753, T214). Its Worksheet Properties Format tab instead has category
  defaults (Data > Standard, plus headers and label categories). F4 now opens a separate
  category-font dialog with Standard, Data, Column Labels, Column Header,
  Row Header, Long Name, Units, Comments and F(x)= family and size controls (GUI 3).
- **Data font defaults.** Optional `Worksheet.font_defaults.data` holds independent family
  and point-size overrides. An empty Data category is omitted. Resolution fills missing manual
  family and size from Data and then Standard, preserving other manual and conditional
  properties and keeping label overrides independent. One sparse
  setting reaches future columns and arbitrarily remote rows without per-cell records. Clone,
  duplicate and project/companion save carry it with the worksheet. The existing batch ReplaceSheet
  path starts with default formatting, matching its existing range-format reset policy. The grid
  cache includes defaults even when no manual ranges exist. Print/image and Excel reuse effective
  style resolution. `.opj` warns and requires its full `.argos` companion for these fonts.
  Excel writes current values and blank cells inside the used rectangle; it cannot retain Argos's
  future-cell inheritance, and import still does not read cell styles.
- **Label size defaults.** Optional `font_defaults.long_name_size_pt`, `units_size_pt` and
  `comments_size_pt` store independent sparse point sizes below manual label ranges. Old sheets
  retain their serialized shape. Each setting covers existing and future columns without
  per-column records, leaves data and other label categories independent,
  and uses the existing 4..96 pt bounds. The F4 dialog keeps category drafts and commits all
  changed categories in one Undo; Cancel/Escape discard unapplied drafts. These draft rules
  and retained manual-label precedence are Argos policy, not measured Native parity. Native
  category sizes/new columns and specific-over-bulk priority were measured (GUI3); family and
  manual-label precedence remain open. Print/image/grid use existing effective label resolution
  and derived geometry; the printout keeps the label
  rows the sheet shows, empty ones too (graphing.md 19.8); worksheet pictures omit label rows with no text.
  Project and OPJ-companion saves preserve the fields; unsupported native OPJ formatting warns.
  Excel writes effective sizes only for exported label rows, reports omitted category styles,
  and leaves data blanks unstyled when only label defaults exist. Future Excel label inheritance
  is not preserved.
- **Label family defaults (documented contract).** Optional `long_name_family`, `units_family`
  and `comments_family` strings extend the existing `font_defaults` object without changing
  its point-size fields. A missing family uses the existing automatic Arial face. Family-only
  edits do not invent size overrides; clearing Automatic removes only the family field. Named
  manual label faces and sizes retain independent precedence. Unknown installed faces use the
  same renderer fallback as Data. Existing/future columns, cloning, native project and OPJ
  companions retain these sparse category settings; `.opj` warns about unsupported formatting.
  Excel writes effective families for requested label rows and warns when family-only labels
  are omitted, leaving data cells/blanks independent. The F4 chooser reuses installed-font
  search and retained category drafts. The official Format-tab manual supports the control
  contract (GUI3); Native family mutation/future inheritance/manual/Automatic parity remains
  unverified after excluded ineffective attempts and a later COM registration refusal. These
  inheritance/reset rules are Argos policies.
- **Column Labels font defaults (T59, 2026-11-21).** The sparse
  `font_defaults.column_labels` entry supplies family and point size independently
  for Long Name, Units, Comments, formula and parameter label cells, including
  future columns. Each manual property wins over the corresponding specific
  category property, which wins over the bulk property. Starting from Automatic
  family or Default size inherits the next level. Project files and OPJ companions
  preserve the entry. Excel writes the resolved fonts for the three supported
  metadata rows and warns when styled label rows are omitted, including formula
  or parameter rows. Grid, print and image export use the worksheet style resolver.
  See GUI 3 for the Origin 2016 size probe and the documented family control.
- **Standard font (T59).** Sparse `font_defaults.standard` supplies the base family and
  point size for the worksheet. Each manual property wins over its category's setting,
  and each category inherits missing parts independently. The default size of 9 pt
  leaves the existing base row heights and widths intact. Grid, print and images use
  the Standard size to scale their base geometry. Excel exports effective cell fonts
  and reports omitted row and column heading fonts. Native projects and OPJ companions
  preserve the setting. See GUI 3 for the Origin 2016 size and family probes.
- **Formula label font (T59).** Sparse `formula_family` and `formula_size_pt`
  override Column Labels and Standard for F(x)= cells, including new columns.
  The fields do not change the stored formula, its evaluated values or the row
  caption. Grid, print, images and project saves use the existing label-font
  path. Excel reports when it omits the styled formula label row.
- **Data colors (T59).** Optional `data_colors.text_color` and `data_colors.fill`
  hold Worksheet Properties defaults for data cells. They fill missing manual
  properties, and conditional colors retain their priority over both. A manual
  transparent fill continues to clear a fill. New rows and columns inherit the
  settings without range records. The grid, print and images use the resolved
  colors. Native projects and OPJ companions preserve the settings. Excel
  writes effective colors for cell values and blanks inside the used rectangle
  and reports that future cells take Excel defaults.
- **Column Labels colors (T59).** Optional `column_label_colors.text_color`
  and `column_label_colors.fill` supply defaults for Long Name, Units, Comments,
  F(x)= and parameter cells, including labels in new columns. Manual label
  properties take precedence. A manual transparent fill uses the ordinary
  label background. The grid, print, worksheet images, project files and OPJ
  companions retain the colors. Excel writes the effective colors on selected
  metadata rows, including their blank cells, and reports omitted styles.
- **Individual label colors (T59).** `label_colors` holds optional text and
  fill overrides for Long Name, Units, Comments and F(x)=. Each property
  resolves from manual cell formatting, then the individual row, then
  Column Labels. New columns inherit the same defaults. Export and project
  persistence follow the Column Labels color rules.
- **Standard colors (T59).** Sparse `standard_colors` provides text color
  for data and column label cells and fill color for data cells. Data,
  Column Labels and individual label properties override Standard
  independently. Heading colors use their own palettes. Conditional and
  manual colors resolve before category defaults. Grid, print and worksheet images
  share the resolution rules. Excel writes a snapshot of the used data
  rectangle and selected label rows and reports omitted styles.
- **Heading colors (T59).** Optional `label_colors.column_header` and
  `label_colors.row_header` store text and fill independently of the heading
  fonts. The column fill also covers the select-all corner. Row colors cover
  numbers and label captions. The grid and print use these styles, worksheet
  images crop the headings, and Excel reports their omission.
- **Missing display (T59).** Optional `view.show_missing_as_blank` controls the
  numeric missing marker in the grid, print and worksheet images. With the
  field absent, the grid hides numeric markers and printed or exported images
  show them. The display option preserves stored values and literal text.
  Native projects and OPJ companions carry the worksheet view setting.
- **Worksheet size (T59).** Optional `view.allocated_rows` stores the grid
  capacity set in Worksheet Properties. Each column still owns its actual
  data length. With no explicit count, sheets use automatic spare rows.
  The grid includes any data extending beyond the allocation. Row and
  column reductions use the existing deletion paths.
  Project saves preserve the allocation. Optional `view.auto_add_rows`
  controls whether a larger viewport increases the allocation. New
  sheets start automatic, and older explicit counts stay fixed until
  Auto Add Rows is selected. Automatic viewport growth is a view
  adjustment and leaves the data and undo history intact.
- **Fit Sheet to Window (T59).** The worksheet stores the Miscellaneous
  switch and the last fitted body row height and column width. The grid
  gives displayed rows and columns equal shares of the space left by the
  headers and labels. Turning Fit off keeps those sizes. Subsequent
  explicit Size measurements replace them, and the worksheet image and
  PDF paths use the saved sizes.
- **Resize Cells to Fit Content (T59).** The worksheet saves the measured
  widths in the existing per-column width fields and body row heights in
  sparse runs of equal logical pixels. The grid, worksheet image and PDF
  use those runs, and dragging the border of a row number sets them, too
  (13b-1). Whole-row insertions and deletions shift the runs, and
  setting All Rows Height replaces them with the uniform measurement.
  Worksheets saved before this feature have no row sizes and use their
  existing automatic or uniform geometry.
- **Ignore Hidden Rows on Plotting and Analysis (T59).** The setting is
  saved per worksheet in `view.ignore_hidden_rows`. New worksheets and older
  saved worksheets start with it checked. Clearing it includes filter-hidden
  values in plotting, fitting and analysis. The worksheet filter controls
  the grid and worksheet export. The setting also refreshes affected
  automatic analysis links and marks manual links pending.
- **Header measurements (T59).** Sparse `view.header_measurements`
  stores the worksheet's explicit column heading height and row heading
  width in grid percentages. Automatic measurements use the worksheet's
  font and label visibility. The stored measurements follow Standard
  font scaling and are independent of the View heading switches. The
  same group saves the top gap in points when nonzero. Its height is
  independent of the Standard font. Print and worksheet images use
  their own geometry.
- **Body measurements (T59).** Sparse `view.cell_measurements` stores
  explicit All Rows Height and All Columns Width percentages. Row height
  applies to data rows, including sparse future rows. An All Columns Width
  edit clears individual width settings and supplies the width of new
  columns. A later Standard point-size edit restores automatic body sizes.
  The grid, print and worksheet images use these settings.
- **Vertical alignment.** Argos stores `v_align` per range (`CellFormat.v_align`), set by an Excel
  import (T826) or by Format Cells, which offers Top or Middle for data cells only. An unset cell and
  Middle look the same, so Middle undoes Top; the grid and print draw Top. Bottom is not offered (open).
  The 2016 selected-A1 Format Cells and Worksheet Properties Data Format/Size probes (GUI 3,
  2026-11-16) found no vertical text-alignment control in those inspected routes. This is Argos's
  own choice, not measured in Origin; other routes and mutation semantics remain unestablished.
  The documentation scope audit in GUI 3 distinguishes the later Data Info/tooltip
  table controls from worksheet ranges; it does not supply the missing worksheet route.
- **Conditional formats.** Conditional fill and text colour override manual ones; bold, italic,
  underline, strikeout, font, size and alignment (horizontal and vertical) stay manual.
- **Maintenance.** Row insert/delete shift, grow, shrink or drop spans of the affected columns
  (a range that covers other columns is split first). Sorts and other row permutations move
  formats with their rows, like cell notes (whole-column formats are unchanged; rows an order
  drops lose theirs, rows beyond the data stay). Column delete and analysis result retirement
  drop ids; duplicate sheet/window and append rename ids. Undo and redo are ordinary document
  steps. After a reorder, records with the same columns and style whose spans touch or overlap
  are merged (a permutation of a fully formatted span is one record again; a partly formatted
  column keeps one record per run of formatted rows). When ranges of different styles overlap,
  only neighbouring records are merged so later-wins order holds. A row removal in place (filter)
  puts an open-ended tail at the new row count, so rows appended later are covered as before.
- **Lookup.** Drawing resolves cells through a per-revision index: per column a sorted list of
  non-overlapping row stretches with their resolved style, found by binary search, so a lookup
  costs O(log n) whatever the number of records.
- **Size.** Font sizes are clamped to 4..96 pt (`clamp_cell_pt`) in the grid, print, PDF and
  image export alike. Origin's measured default is Arial 9 pt. The grid converts points to
  logical pixels by 4/3; print scales by its existing default font over 9 pt. Installed faces
  and derived row geometry keep enlarged cells visible in grid/print/image output. Geometry
  uses format intervals, not one record per data row. Derived heights can shrink with the font;
  Origin retains enlarged row heights, which the current model cannot persist.
- **Files.** `.argos` and the `.opj` companion keep everything. The `.opj` writer holds none and
  warns ("N sheet(s) have cell formatting ..."). Excel export combines resolved manual styles
  with each column's numeric/date/time code. Fonts use the worksheet default Arial 9 pt,
  explicit sizes use the same 4..96 pt clamp, and bold/italic/underline, RGB text/fill and
  horizontal alignment are retained. Number values stay numeric and mixed/text cells stay text;
  pre-1900 dates retain the existing plain-number fallback and warning, with their cell style.
  Long-name/units/comments styles follow the label rows actually requested by the export;
  short names use the default style. Blank styled cells inside the existing data rectangle are
  included. Open-ended ranges do not create extra rows; explicit formatting outside that rectangle
  and omitted label-row formatting generate warnings. Future-cell styling is not exported.
  Conditional colours use the existing effective precedence as a static snapshot, with a warning
  that rules are not written. Transparent resets remain resets; partial alpha is written as
  opaque RGB with a warning. These are Argos export choices, not new Origin measurements.
  The Excel importer still reads data/column number formats rather than cell styles.

## 13b-1. Row height with the mouse (T819, 2026-12-24, partly from Origin's documentation, not measured)

The bottom border of a row number (its lowest 4 px, a third of a row lower than 12 px) takes hold of the row's height.

*Documented by OriginLab:* dragging a row header's border changes the height of its row
([Arranging the Worksheet](https://docs.originlab.com/origin-help/arrange-wks/)). The two pages differ on several
rows: that one says one row at a time, [FAQ-475](https://www.originlab.com/doc/Quick-Help/Resize-MultiColRow-WH) that
dragging the bottom edge of several selected whole rows sizes them all. Argos follows the FAQ. A double click that fits
the row is only reported by a user ([forum](https://my.originlab.com/forum/topic.asp?TOPIC_ID=22077), Origin 9.1).

*Everything else is Argos's choice; nothing of it was measured in Origin.* The comparisons with Origin of 2026-12-24
did not try it either. They give only the usual height of a row: 16 px in the window (gui-look.md), 12 pt in print
(graphing.md 19.8), which is what Argos has.

- **Drag.** A line shows where the row will end and a label the height in pixels; the sheet changes when the button is
  let go, in one undo step ("Row height"). Escape, an undo or redo meanwhile, or another sheet in its place ends the
  drag without a change; other edits, such as a data file that is read again, do not. The editor of a cell stays open
  with its text and the keyboard, also when the drag or the wheel takes its row out of view; typing then brings the
  cell back (also after a sideways scroll, and while rows or columns are selected, T825), and the text is stored by
  whatever would have stored it in view. The wheel scrolls during a drag, as far as the sheet goes. A release at the old
  height is no step, and neither is a press that never moves.
- **Several rows.** When the row is one of several selected whole rows, or the whole sheet is selected, all of them get
  the height beside the pointer, from the border of any of them, not only the last one's, and also when the dragged row
  itself had that height before. Else only the dragged row does.
- **Double click.** Fits the row, or all selected rows, to their text at the present column widths ("Fit row height"):
  wrapped text gets all its lines, column widths stay, pictures and graphs in cells are not counted. A cell without Wrap
  Text counts as one line even when its text has line breaks, because the grid shows only the first. A row that needs no
  more than its fonts loses its set height and the height kept after a smaller font, and follows its fonts again. With
  All Rows Height, or the sizes that Fit Sheet to Window left, it gets that height as its own instead.
- **Limits.** A drag stops at one line of the row's largest font, so that it hides no text; a row that is lower already
  keeps its height as its limit. The most is 4000 px. Each of several rows has its own limit.
- **Clicks.** A click on the border selects the row like a click on its number, with Shift too, and a right click opens
  the row's menu. Only when the row is already selected does the selection stay as it is, so that a double click fits
  all selected rows.
- **Filter.** Only rows that show change. A height belongs to the row number and not to the place on the screen; a sort
  leaves it where it is, as before.
- **Not there** while Fit Sheet to Window is on (all rows share the window's height), on the label rows (their height
  comes from their fonts), and without row headers.

**Model.** The heights are in the sheet's `row_sizes`, the field Resize Cells to Fit Content (T59) writes, in runs of
equal grid pixels; no new field, so older files open unchanged and an older Argos that knows the field shows them.
`RowSizes::set_runs` changes many runs in one pass (a filter over 100,000 rows can give 50,000).

**Corrections that came with it:**

- **Rows inserted or deleted.** Heights now move with whole rows also when the sheet has a calculated column
  (Recalculate Auto or Manual). Such a column keeps its own cells and was taken for a column that had not been
  included, so the heights stayed while the data moved. Rows inserted in some columns only still leave the heights.
- **Paper and pictures.** A row lower than its type because of its own height was printed without its text, and without
  its row number on a layout page (printed sheets and pictures have no row numbers, graphing.md 19.8). This
  could happen without a drag, by a larger font given later or a sort that moves larger text into the row.
  The text is now drawn and clipped to its cell, as in the grid. Under All Rows Height and the sizes of Fit
  Sheet to Window such text is still left out.
- **Resize Cells to Fit Content** measures like the double click and had two faults: wrapped text of many lines lost its
  last one at some type sizes (5 lines at 12 pt, 8 at 10 pt), and a cell without Wrap Text got a line for each line
  break in its text.
- **`.opj` files** hold no row heights. Saving a sheet whose only extra was a set height said nothing and wrote no
  companion; it now warns ("N sheet(s) have rows with a height of their own ...") and the companion keeps them. Excel
  export writes no row heights.

## 13c. Fill Column With patterns (T74, measured 2026-11-15, Origin 2016)

Column > Fill Column With (and the column header's Fill Column with) > A set of Numbers..., A set of
Date/Time values..., Arbitrary set of Text&Numeric values... are Origin's X-Functions `patternN`,
`patternD`, `patternT`. Measured by running them from LabTalk (`tools/origin-ref/run-labtalk-lines.ps1`,
`re-workspace/scratch/t74/f1` and `f2`, local only; the patternD cases below were run again on 2026-12-14,
`re-workspace/scratch/t74-windows/patternD.out.txt`) and copied in `argos_core::fill_pattern`
(tests `crates/core/src/fill_pattern/tests.rs` hold the measured cases):

- **Run**: from `from` toward `to` by `inc`, `to` included when a step lands on it (1 to 10 by 3 is 1, 4,
  7, 10; 1 to 2 by 0.25 has five values). An increment that points away from `to` writes nothing (5 to 1
  by 1), by -1 it counts down.
- **Repeat mode**: each value `onerepeat` times in a row, the run `seqrepeat` times (1 to 3, 2 and 3 gives
  1, 1, 2, 2, 3, 3 three times, 18 rows); the set size is not used.
- **Random mode**: `size` values drawn from the run with replacement (1 to 4, size 7 gave 4 3 3 1 2 2 1).
  Random dates without a size fill as many rows as the sheet has (9 there); the window always gives a size (Auto).
- **Dates and times**: the unit is a fixed length: a week is 7 days, a **month 31 days** (Jan 31 by one
  month: Jan 31, Mar 3, Apr 3, May 4, Jun 4) and a **year 365 days** (2024-01-01 plus a year is
  2024-12-31); seconds, minutes and hours as fractions of a day. The column becomes a Date column (Origin
  format 4) or, for times, a Time column (format 3); a text fill leaves Text & Numeric (format 7).
- **Rows**: the fill writes from the first row; rows below it keep their values (1 to 3 into a column of 1
  to 8 leaves 4 to 8). Argos also drops the column's formula, since the values no longer follow it.
- **Text items** (measured 2026-12-23 by running `patternT text:=` from LabTalk; 4892 texts in
  `crates/core/src/fill_pattern/origin_text_items.json`; raw outputs in `re-workspace/scratch/expr/pt/` and
  `expr/br/`, local only): blanks at the end of the text are dropped and an ideographic space becomes a space; items
  are split at blanks (space, tab; not a no-break space) that are neither inside quotes nor inside brackets. Every `"`
  opens or closes, wherever it stands. A `(`, `[` or `{` outside quotes and brackets opens a group; inside it only
  brackets of that same kind (outside quotes) are counted, so `([)` is closed and `(]` is not. An open quote or group
  runs to the end (`(b c d`); a stray closer is an ordinary character. So `a (b c) d`, `[a b]`, `((a b) c)` and
  `New York (NY state)`'s `(NY state)` are each one item. The quotes are removed only from an item that starts and
  ends with one, holds no other, and leaves no group open (`"New York"`; `"(a"` keeps them); all other quotes stay
  (`a"b c"`, `""b`, `"a""b"`, `""""`, a lone `"`). From such a quoted item a bracket pair around the whole value goes
  too, again and again (`"((a))"` and `"{(a)}"` are `a`, `"( a )"` is ` a `), with the blanks around the pair; a pair
  stays when what it holds leaves a group open or has a closer of the pair's own kind (`(a)(b)`, `()()`, `(x))`,
  `([)]` stay; `(]a)` is `]a`). Unquoted brackets stay (`(5)` is text). A quoted run of blanks, `"()"` and `"[ ]"`
  are the empty item. Nothing is refused. An empty item takes its row in the sequence. An item that reads as a number
  is stored as one (`007` is 7, `"1.50"` is 1.5, `"(1e3)"` is 1000, `.5`, `1e3`; `-.` and `+.` are 0; `1e400` and
  `1e-400` are missing); `inf`, `nan`, `.`, `1d3`, `$5` stay text. 2500 random texts with brackets, quotes and blanks
  made after the rule was fixed all agree. Not measured: text typed into the window itself (LabTalk strips the quotes
  around an argument that starts and ends with one, so every text was measured with `z ` before it), line breaks, a
  tab inside a group (the dump splits its columns at tabs), and `%(...)` or `$(...)`, which LabTalk substitutes before
  `patternT` sees them. Also not covered: a text that holds both a double quote and `+`. None of the 4892 measured
  texts does, and through LabTalk `patternT` writes nothing for such a text (`z +"'a b`, `z + "1{"`, `z +"a" b`;
  `z + 1{` and `z "1{"` are written), so "all agree" and "Nothing is refused" say nothing about them; Argos splits
  them by the rule above.
- **Windows** (measured 2026-12-12 and captured again 2026-12-14 by opening the three X-Function windows with
  `tools/origin-ref/origin-dialog.ps1 -Command 'patternN irng:=col(3) -d;'` (also `patternD`, `patternT`) on a 5-row
  and a 20-row sheet; control lists (`*.controls.txt`) and pictures (`*.png`), local only, in
  `re-workspace/scratch/t74-windows/`: `n1` (Numbers: `first`, `n2` repeats 2 and 3, `n3` Random, `n4` Auto
  unticked and 7 typed), `n5-20rows`, `d1` (Date), `d2-time` (Time, and `d4` Random on Time), `d5-daterandom`,
  `d6-time-display` (Time with another Display), `t1` (Text: `first` empty, `t2` with `a b "c d"`);
  the ComboBox lines of the lists hold every Display and unit item). What a list does not show, the greyed state, is
  read from the picture (`n1/n3.png`). The Display lists, From/To and Totals that depend on the date and time of day
  are given below as they were on 2026-12-14, 04:15.
  All three are X-Function windows titled "<description>: <function>" (`A set of Numbers: patternN`, `A set of
  Date/Time Values: patternD`, `Arbitrary set of Text&Numeric Values: patternT`), with the Dialog Theme row, the
  Description row (`Set column value for the selected column with numeric patterned data`, `... with date/time
  patterned data`, `... with arbitrary strings patterned data`), a bordered group of rows (bold label left,
  box at x 214 of the group), and OK and Cancel at the bottom right. The rows, top to bottom:
  - Numbers: From 1, To 10, Increment 1, Mode (Repeat ticked, Random), Repeat Times for Each Value 1, Repeat
    Times for The Sequence 1, Total Number of Whole Set.
  - Date/Time: Format (Date ticked, Time), Display (a list), From, To, Increment 1, Increment Unit (Second,
    Minute, Hour selected, Day, Week, Month, Year), then Mode, the two repeat counts and the Total as above.
    Date format: Display has 22 items (today's date as `12/14/2026`, the long date, `Dec 14`, `12/14`, `14`,
    `Mon` (the weekday), `M`, `2026`, `26`, the date with `HH:mm` and `HH:mm:ss`, `yyMMdd`, `yyMMdd HH:mm`, `yyMMdd HH:mm:ss`,
    `yyMMdd HHmm`, `yyMMdd HHmmss`, `Dec`, `D`, `Q4`, two Global Custom items (a date with dashes and a time of day)
    and Custom Display); From is today and To ten days later (12/14/2026 and 12/24/2026, shown in the Display;
    date boxes with a drop-down and a spin button), Total 241 (ten days by the Hour unit, both ends counted). Time format: Display has 18 items (`HH:mm` selected, `HH`, `HH:mm:ss`, `HH:mm:ss.##`,
    `hh pm`, `hh:mm pm`, `mm:ss`, `mm:ss.##`, `HHmm`, `HHmmss`, `HH:mm:ss.###`, `DDD`, `DDD:HH`, `DDD:HH:mm`,
    `DDD:HH:mm:ss`, `DDD:HH:mm:ss.##`, `DDD:HH:mm:ss.######`, Custom Display); From and To are plain boxes
    reading `00:00` and the time of day of the moment the window opened (`04:15`; with `HH:mm:ss.##` picked
    in a later run: `00:00:00.00` and `04:35:43.83`), Total 5 (hours 0 to 4 by the Hour unit). Choosing Time
    shows its list with `HH:mm` selected. The Time window is 3 px taller than the Date one (406 px against
    403 px, `d2-time` and `d1`); the Random state of both is in `d2-time/d4` and `d5-daterandom/d5`.
  - Text: Text to Repeat (a multi-line box 93 px high, where an edit box is 18 px), the blue hint `Use whitespace as
    separator, eg. Boston "New York" Chicago` under it, Mode, the two repeat counts and the Total (10 while the
    box is empty). While the box is empty a red line at the bottom reads `Text to Repeat can not be empty.` and
    OK is greyed; typing removes it (`a b "c d"` gave Total 3 = the three items).
  - The Total Number of Whole Set is a blue read-only number in Repeat mode: items of the run times the two
    repeat counts (10 values, 2 and 3: 60, `n1/n2`; a three-item text: 3, `t1/t2`). **Random** mode greys (does not hide) both
    repeat counts and turns the Total into a box with an **Auto** check box to its right, ticked: Auto shows the
    number of rows of the sheet (a 5-row sheet showed 5 in `n1/n3`, a 20-row sheet showed 20 in `n5-20rows/n5`, for an empty target column);
    unticked, the box is typed in (7 was taken, `n1/n4`). The window is wider by the Auto box (406 px
    against 371 px for Numbers, `n1/n3` and `n1/first`). Dates and text
    take the same Mode, repeat counts and Total as numbers (patternD does repeat each value and the run: dates
    1 to 3 with 2 and 2 wrote 12 rows; a random set of size 4 wrote 4 values; a time fill 0 to 0.1 by an hour
  with each value twice wrote 0, 0, 1/24, 1/24, 2/24, 2/24; raw output
  `re-workspace/scratch/t74-windows/patternD.out.txt`, script `patternD.lines.txt`).
  Argos's own choices, not Origin measurements: OK fills every selected column in one undo step ("Fill column"),
  and a refused fill (no text item) keeps the window open with the reason. Not measured: the Custom Display and Global Custom items (Argos
  greys them, it has no user formats), and the date boxes' spin-button steps.
- **Row Numbers, Uniform Random Numbers, Normal Random Numbers** (T63 group H, 2026-11-19, documented; row counts
  measured in Origin 2016 on 2026-12-02, `re-workspace/scratch/t63-fill`, local only). They have no window: they
  fill every selected column at once, one undo step ("Fill column"), from the Column menu or the column header's
  Fill Column with submenu.
  - Row Numbers writes 1, 2, 3, ... and the random items write uniform numbers on [0, 1) (as `rnd()`) or normal
    numbers with mean 0 and SD 1 (as `grnd()`). Each column gets its own random numbers.
  - On whole columns they write every row of the sheet (its longest column: Row Numbers on an empty B next to a
    5-row A wrote 1 to 5), and 32 rows into a sheet without rows (Origin's new sheet has 32; it wrote 41 when the
    maximized window had grown the sheet to 41 rows, which Argos's sheets do not do). Text cells and the
    column's formula go; the number format stays.
  - On a selected range of two or more cells they write only those cells (`Project::fill_quick_rows`): Row
    Numbers on C2:C4 of an empty C wrote 2, 3 and 4 (each cell's own row number) and left C1 empty. The column's
    other cells keep their values. One selected cell fills the whole column (Argos's rule, not measured).
  - Not measured: several columns at once and the random items (the automated menu did not open their submenu
    reliably), and Origin's generator.

## 13d. Sampling interval (T84, measured 2026-11-16, Origin 2016)

Column > Set Sampling Interval... and Show X Column... (and the same two items of the column header's
menu) are Origin's X-Functions `colint` (Initial X Value, default 1; X Increment, default 1; Units; Long
Name) and `colshowx` (Clear Sampling Interval, default off). Measured from LabTalk
(`tools/origin-ref/run-labtalk-lines.ps1`, `re-workspace/scratch/t84/s1`-`s3`, local only) and copied in
`argos_core::sampling` (tests `crates/core/src/sampling/tests.rs`):

- **The interval** gives row `i` (from 0) the X value `x0 + i * inc`, with an X long name and units
  (`wks.col.xinit`, `xinc`, `xname$`, `xunits$`; `xof()` gave 0 to 2 for x0 = 0, inc = 0.5). An initial
  value and increment of 1 clear it (Origin's own hint in the window). Several selected columns get the
  same interval.
- **Plots** of the column use the interval even when an X column stands to its left: a scatter of B with
  x0 = 0, inc = 0.5 drew X from 0 to 2 (axis -0.5 to 2.5), not the X column's 1 to 5. Argos gives such a
  plot no X column and draws it at the interval; the X axis title is the interval's long name and units
  (Argos's choice; Origin's title not measured). A negative increment works (100, 98, 96).
- **Show X Column** inserts a new column directly left of the column, named as a new column (the next
  free letter: E, then F), with the interval's long name and units and as many rows as the column (3 for
  a 3-row column in a 5-row sheet). Without Clear Sampling Interval it is a **Disregard** column (type 2)
  and the interval stays, so plots still use the interval; with it, it is an **X** column (type 4) and the
  interval is cleared, so the column now plots against it (axis 95 to 101 for 100, 98, 96). Showing it
  again inserts another copy. A column without an interval shows nothing: Origin's `colshowx` fails; Argos
  keeps the window open with "column B has no sampling interval to show" and changes nothing.
- **Windows** (Argos's layout; Origin's windows not opened): Set Sampling Interval has the four fields
  filled from the first selected column's interval (1, 1 and empty without one) and Origin's hint line; Show
  X Column has the one check box. OK changes every selected column, one undo step each ("Set sampling
  interval", "Show X column").
- **Files**: the interval is saved with the column in `.argos` (`"sampling": {"x0", "inc", "long_name",
  "units"}`). Since T303 the `.opj` reader and writer keep the first X and the step where Origin does (the
  column record's `0x1D2`/`0x1DA`, opj-format 4.3); only the interval's X long name and units are not in
  the `.opj` written (the save warning names them, the companion keeps them).
- **Analysis and every plot (T304)**: analysis tools take a column with an interval at its interval, not
  at the sheet's X column or the row number (Integrate of y = x on 0..10 with x0 = 0, inc = 0.5 gives 25);
  a plot whose Y column has an interval draws it there even when the plot names an X column (as plots
  made by analysis tools or Add Plot can), with the interval's title on the X axis. Origin writes such a
  column as belonging to no X column (T303).
- **From X Column** (T228, Argos's button, **not measured**; Origin's `vinc` / `vinc_check` X-Functions
  are for internal use): when the first selected column has an X column, Set Sampling Interval has a
  "From X Column" button. It checks the X values (up to the last number) the way `vinc` does: the mean
  step is (last - first) / (count - 1), and the column is evenly spaced when no step differs from it by
  more than 1e-6 of the step (`argos_core::sampling::check_increment`, Argos's tolerance). Evenly spaced,
  the button fills Initial X Value with the first value and X Increment with the mean step, and Units and
  Long Name with the X column's when it has them; otherwise the window says "X column A is not evenly
  spaced: a step differs from the mean step M by D" (or "needs at least two numbers and no gaps" for
  fewer than two numbers, a missing value or a zero step) and changes nothing. The X column stays.
- **Origin's `vinc` and `vinc_check`, measured (T371, Origin 2016, 2026-11-22, probes
  `re-workspace/scratch/t371`, local only).** `vinc` gives the mean step and the **sample** standard
  deviation of the steps (steps 1, 1.04, 0.96: mean 1, sd 0.04; steps 1, 2: mean 1.5, sd 0.7071). `vinc_check`
  (default tolerance 0.05) passes when the **largest** deviation of a step from the mean step is at most
  tolerance x |mean step|: steps 1, 1, 1, 1.045, 0.955 (sd 0.032) fail at 0.044 and pass at 0.046; steps 10,
  10.4, 9.6 and 0.1, 0.104, 0.096 pass at 0.05 and fail at 0.039 (relative). It then returns the mean step
  (negative for falling values); otherwise it fails and returns 0, also for a single value. A missing cell is
  read as about 0 (steps 1, -1, 3 for 0, 1, missing, 3). `check_increment` is the same test, with the sample
  standard deviation as `sd` and `ORIGIN_TOLERANCE` = 0.05; Argos refuses a missing value instead, and From X
  Column keeps the 1e-6 tolerance because the interval then replaces the X values exactly.

## 13e. Swap Columns and Paste Transpose (T86, 2026-11-16)

- **Swap Columns...** (the column header's menu) is Origin 2016's `colswap`, measured from LabTalk
  (`re-workspace/scratch/t86/w1`, local only; `crates/core/tests/it/swap_transpose.rs`): with exactly two
  columns selected they exchange places, each taking everything of its own along (B and D of A..E give A,
  D, C, B, E; D keeps its long name, units, Y-error designation and width, B its width of 12). With one or
  three columns selected `colswap` fails and nothing changes; Argos says "Select exactly two columns to
  swap". One undo step ("Swap columns"). Origin opened no window from LabTalk; Argos opens none.
- **Paste Transpose** (Edit menu and the data cell's menu) pastes the clipboard's block with its rows as
  columns and its columns as rows, at the active cell, by the rules of an ordinary paste (section 13.3:
  columns added at the right when needed, an empty column takes the type of what is pasted, a number
  column with data keeps its type, columns a formula keeps up to date are left alone). Short rows of the
  text give empty cells. One undo step ("Paste transpose"); the next ordinary paste is not transposed.
  Argos's rule, not measured in Origin (a menu-only command that a script cannot reach with the
  clipboard).

## 13e-1. Edit > Select...: select or hide columns by a condition (T756, 2026-12-22, from Origin's documentation, not measured)

**What Origin documents** ([Select or Hide Columns](https://docs.originlab.com/origin-help/select-or-hide-cols/),
[FAQ-783](https://docs.originlab.com/quick-help/select_column_by_label_or_index/); read through a search engine's
extracts, the pages themselves could not be opened): Edit > Select... opens the window Select, which picks whole
columns, not a range of cells. Its Mode is one of

- **By Column Label:** a label row (Long Name, Units, Comments, ...), an operator (`=`, `<`, `<=`, `>`, `>=`, `!=`) and
  a String, in which `*` stands for any text and `?` for one character;
- **By Select N columns and Skip M columns:** N, M and Start, the first column (1, 4 and 5 give every fifth column);
- **By LabTalk Script.**

Select selects the columns that fit, Hide hides them, and "Columns Found" shows how many there were.

**In Argos** the window has the first two modes. Label lists Long Name, Units, Comments, F(x)=, Sampling Interval and
the user parameter rows, whether the sheet shows them or not. Select makes the found columns the selection, as clicks
on their heads would, and scrolls the first one into view; it is no edit. Hide is the undo step "Hide columns" of the
column menu. The window works on the active sheet of its workbook, which its title names (`Select - [Book1]Sheet1`),
and stays open until Close or Esc. Columns Found is empty after a change to another sheet.

**Argos's choices, not documented:** letter case does not count. Two numbers compare as numbers (`9` is less than
`10`), anything else as text. An empty label is never less or greater than anything; `=` with an empty String finds
the columns without that label. A hidden column counts in N and M but is not found. When nothing fits, the selection
stays as it was.

**Not done:** By LabTalk Script (Argos has no LabTalk).

## 13f. Column data range: Set As Begin, Set As End, Reset to Full Range (T87, measured 2026-11-16)

Edit > Set As Begin, Set As End and Reset to Full Range (workbook), and the data cell's Set as Begin and
Set as End. Measured in Origin 2016 with the LabTalk commands behind them (`set col(B) -b n`, `-e n`,
`get col(B) -b`; `re-workspace/scratch/t87/r1` and a screenshot, local only) and copied in
`argos_core::data_range`:

- A column's **data range** is its rows from a begin to an end; the values outside stay stored (a dump of
  the sheet still read them, and setting begin 1 and end 6 brought them back).
- The **worksheet shows the cells outside blank** (B begun at row 3: rows 1 and 2 empty; C ended at row 4:
  rows 5 and 6 empty).
- **Plots and statistics use only the rows inside**: B (10 to 60) from row 2 to 4 gave `stats` n = 3, mean
  30, and its scatter's X axis went from 1.5 to 4.5. Argos's plots leave the rows out;
  Statistics on Columns and Rows now also use the saved ranges (T126/T127 below), and curve fits and gadgets (13f.3). Other analysis readers remain open.
- **Argos's commands**: Set As Begin makes the top selected row the first row of every selected column's
  range, Set As End the bottom selected row the last; a begin after the end drops the end (and the other
  way round). Reset to Full Range clears the range of every column of the active sheet. One undo step each
  ("Set as begin", "Set as end", "Reset to full range"). Which columns Origin's menu commands change was
  not checked in its window.
- **Files**: saved with the column in `.argos` (`"data_range": {"begin", "end"}`, rows from 0). The `.opj`
  written here does not hold it: the save warning names it, and the companion keeps it. The graph's own
  Data > Reset to Full Range (display range of a plot) is a different command and stays grey.

### 13f.1 Descriptive Statistics on Columns (T126, 2026-11-17)

The descriptive column reader intersects the existing resolved request rows with
that Y column's saved Begin/End range, before calling the unchanged statistics
calculator. The T87 accepted 2016 fixture above is the numeric reference: values
10..60 with rows 2..4 yield N=3, mean30, SD10 and sum90. No new Native run or COM
retry was made. The [current FAQ-1101](https://docs.originlab.com/quick-help/set-as-begin/)
describes clearing/deleting and 2021/2022 menu changes; those are not substituted
for the accepted non-destructive 2016 column-range fixture.

Explicit row/XBetween requests intersect the saved Y range using original row
indices. Each selected column has its own range; a different X column's saved
range does not restrict univariate Y statistics. Outside rows are excluded and
do not increase Missing. Existing mask/filter/missing handling within the
intersection, units, report layout, all optional statistics and output history
stay unchanged. Empty intersections use existing empty statistics (N=0,
Missing=0, sum0, undefined values NaN), an explicit Argos edge policy. Bounds are
clamped with a saturating inclusive-end conversion, including persisted ranges
beyond the available data. Source data and range metadata remain untouched.

This T126 slice changes only Statistics on Columns; the row reader follows in
T127 below. Inferential tests, distribution/categorical tools and other
analysis readers remain T87 leftovers (curve fits and gadgets: 13f.3). No shared input-loader, Core model, IO/schema, grid or menu changes.

### 13f.2 Statistics on Rows (T127, 2026-11-17)

The [official rowstats reference](https://docs.originlab.com/x-function/ref/rowstats/)
describes seven row quantities within an input range. The [Statistics on Rows
guide](https://docs.originlab.com/origin-help/statistics-on-rows/) excludes missing
observations. With the existing T87 saved-range contract, Argos now admits a
contributor at its original worksheet row only when both the resolved request span
and that column's own Begin/End range contain the row. This per-column intersection
is explicit Argos policy, not a fresh Native2016 rowstats measurement; no COM retry
or repair was made. Each input's range is resolved once, not once per output cell.

No rows are compressed or shifted. Existing mask/filter handling, numerical
formulas, output length/order/units/comments, seven quantity switches and insertion
behind the last selected column remain. An unselected X column's saved range does
not remove another contributor. A row without eligible numbers retains the
existing all-missing rowstats outputs, including Number of Points and Sum (unlike
T126's empty column summary zeros); a single number has no SD or SEM. Stored source
values and range metadata stay fixed. Only row_statistics and its call change;
the shared input loader, T126 reader, other tools, model and IO/schema stay fixed.

### 13f.3 Curve fits and gadgets (T87, 2026-12-31)

Argos's choice, not measured in Origin: the data range also applies to the curve fits and the graph gadgets,
as the plots and statistics above do.

- **Linear and nonlinear fits** (`Project::fit`, global and concatenated fits): the chosen rows are narrowed to
  the rows inside the Y column's range and inside the X column's range (when that has one). The fit, its
  statistics, notes ("2 to 4"), fitted and residual columns use only those rows; the result columns keep the
  sheet's length, with missing values outside. Rows asked for outside the range are refused with
  "the data range of column ... (Set As Begin / Set As End) has no row among the chosen rows", and no sheet is added.
  An X interval ("X from ... to") is looked for among the rows inside the range: where X repeats (a cyclic sweep), its
  first run inside the range is fitted, not its first run on the whole column. Implicit fits do the same.
- **Multiple regression, best subsets, surface, implicit and compare-datasets fits**: each column's values outside
  its own range are missing, in their original row positions; the engines leave missing rows out.
- **Gadgets** (the Y column's range of the plot, as the plot draws it): the points a gadget measures are the rows
  inside that range, also for Cluster (its counts and copied points). The X column's range does not restrict the
  gadgets. New Output of Integrate integrates the first run of its X interval inside that range (the same area as
  the gadget shows, also where X repeats), and Quick Peaks writes each peak's worksheet row, not its place among the rows it measured.
- **Not changed**: the shared loader of the other analysis tools (a range on one column would misalign tools that
  pair columns) and find-X/find-Y input; the saved-range support of those tools remains open.

## 13g. Copy Columns to (T89, measured 2026-11-16, Origin 2016)

The column header's Copy Columns to... is Origin's `colcopy` (Source Column(s); Destination Column(s),
default `<new>!<new>`; Copy Data, Copy Format, Ignore Hidden Rows, Long Name, Units, Comments, Parameters,
User-Defined Parameters, all on). Measured from LabTalk (`re-workspace/scratch/t89/c1`, `c2`, local only)
and copied in `argos_core::copy_columns`:

- **No destination** (`<new>!<new>`): a new sheet of the source's book (Sheet2, Sheet3, ...; corrected
  2026-12-02, `t89/c8`: the 2026-11-16 note said a new book, but its own output showed the source book); the
  copies are named A, B, ... from its first column and keep their designation (a Y-error column stays one),
  long name, units, comments and display format (3 decimals stayed 3). The formula is not copied, the values
  are.
- **Parameters and User-Defined Parameters** (measured 2026-12-02, `re-workspace/scratch/t89/c3`-`c9`; the
  options are `para` and `usrdef`, both on by default; Origin 2016 has no `interval`, `mask` or `cell`
  option): `para` copies the system Parameters label row (P); unticked, a new copy's P is empty and an
  overwritten column keeps its own. `usrdef` copies the user-defined parameters by name: the source's row
  overwrites the destination's row of the same name, a name the destination lacks is added as a new row,
  and the destination's other rows keep their values; unticked, a new sheet gets no user parameter row and
  an overwritten column keeps its own. Argos has no system Parameters row, so only User-Defined Parameters
  has a box; it copies by name as measured.
- **Into a column** (`orng:=[Dst]Sheet1!col(B)`): two copies overwrote B and filled C (a new column after
  the last, a Y-error column as its source); B kept its short name and took the copy's long name. The
  sheet grows to the copies' rows.
- **`<new>` column**: added after the last column with the next letter (D). **`<new>!<new>`** in a book:
  a new sheet (Sheet2).
- **Origin's window** (measured 2026-12-12 from the dialog, `re-workspace/scratch/t89-copycols/dlg2`, `dlg3`,
  title "Copy Columns to: colcopy", description "Copy column data with format and column labels"): Recalculate
  (None, Auto, Manual; default Manual), Source Column(s) (`[Book1]Sheet1!col(B)`), Destination Column(s)
  (`<new>!<new>`), then Copy Data, Copy Format, Ignore Hidden Rows (all on), and the Copy Labels group
  (starts collapsed) with Long Name, Units, Comments, Parameters, User-Defined Parameters. Clearing Copy Data
  leaves Ignore Hidden Rows enabled (it then has no effect). Argos's window follows the order of the boxes and
  the collapsed Copy Labels group; Parameters is shown greyed (Argos has no system Parameters row). Its
  destination chooser is Argos's: New sheet in a workbook (the default, the source's book) / New book /
  Columns of a sheet (workbook, sheet, and the first column overwritten or `<new>` after the last); the
  Recalculate box is not copied (Argos's Mirror box takes the place of Recalculate Auto).
- **What each box does** (measured 2026-12-12 from LabTalk `colcopy ... lname:=0` etc. into an existing
  column and into `<new>!<new>`, `re-workspace/scratch/t89-copycols/b3`-`b6`; source B 10..40 with Long Name
  Bee, Units mA, Comments note, width 15, 3 decimals; destination B 7..9 with DstLong, V, own, width 8, 5
  decimals):
  - Long Name, Units and Comments each copy their own label; unticked, an overwritten column keeps its own text
    and a new column's is empty. The other two are unaffected.
  - Copy Format carries the **designation** (an X source gives an X copy) and the display format (3 decimals)
    but **not the column width** (stays 8). Unticked, an overwritten column keeps its own designation and
    display format and a new column is Y with the default display (0 decimals); the labels and data still
    copy.
  - Copy Data unticked **empties** the destination column (an overwritten B ends with no cells, a new column
    is empty); labels and format still copy as their boxes say. With Copy Data on, the data and the
    source's rows replace the column's. Formula behaviour with Copy Data off was not measured
    (`b7`, `b8`: LabTalk could not give the destination a readable formula); Argos keeps the destination's
    formula in that case.
  - Everything off leaves an overwritten column's labels, display format and designation as they were and
    still copies the data (`b3` "all0").
  - Setting a Y-error designation on a column right after A and copying it crashed Origin (LabTalk RPC
    failure), so Copy Format with that designation was measured with an X source instead.
  An unticked part leaves the destination's own for the parameter rows and, as measured above, for the
  labels, format and designation. One undo step ("Copy columns").

Ignore Hidden Rows starts checked. It copies only rows shown by each source sheet's active
filter and compacts them in their original order. Clearing the option copies all stored rows.
The option applies when Copy Data is on. Argos preserves source data and filters, keeps missing
cells and storage types, and stops a short column after its last stored row when compacting.
The existing row order is captured before any destination column is overwritten. These
details use Argos's row model. The filter-copy contract and default come from the
[Origin `colcopy` reference](https://docs.originlab.com/x-function/ref/colcopy/).

## 13g-1. Mirror columns (T435, Origin 2026b's mirror columns; Argos's own design)

Copy Columns to... has "Mirror (live): the copies follow their source columns" (`Project::mirror_columns_to`).
The copies go where Copy Columns to puts them (new book, new sheet, a sheet's columns), every row (Copy Data and
Ignore Hidden Rows do not apply), with the labels and format the other boxes choose. Each copy then gets the
reference `["Book"]"Sheet"!col(A)` to its source (the book's and sheet's short names) with Recalculate Auto:
it follows every edit of the source inside the same undo step, is locked against typing like any recalculating
column, and a text column's mirror shows the same text (Text & Numeric). An empty comment becomes "Mirror of
<reference>". The copy remembers its source (`Column::mirror_of`, saved in the project): `Project::mirror_source`
and `Project::mirrors_of` give the relationship both ways while the mirror formula stays; giving the column
another formula ends it. One undo step ("Mirror columns").

Mirror Sheet (T586) on the sheet tab's menu, after Duplicate: a new last sheet, active, named after the source
with `_Mirror` (`Sheet1_Mirror`, then `Sheet1_Mirror2`...), whose columns mirror every column of the sheet as
above (`Project::mirror_sheet`; the long name, when the source has one, gets " (mirror)"). One undo step ("Mirror
sheet"); refused for a sheet without columns. The sheet is marked as a mirror sheet (`Worksheet::mirror_sheet`,
saved): a column added to the source later gets its mirror in the same undo step, and the mirror sheet keeps its
mirrors in the source's column order, its own other columns after them (T615). A column deleted from the source
leaves its mirror with a broken formula (the red lock); it is not removed.

Mirrors follow renames (T615): after every edit (`Project::sync_mirrors`, before the recalculation) a mirror whose
source book, sheet or column was renamed gets the new reference, so it keeps following.

The relationship is shown (T586): the lock in a mirror's formula row says "Mirror: follows its source column",
and Column Properties has a Mirror box while the column has a source or mirrors: "Mirror of [Book1]Sheet1!B"
with Stop Mirroring, and "Mirrored by" with one line per mirror (`Project::column_place`). Go To Source and each mirror's Go To show
that column (as Project Browser's Go To does) and leave the window open (T615). Stop Mirroring
(`Project::stop_mirroring`) keeps the values as plain data: Recalculate None, the formula kept as history, the
source forgotten; one undo step ("Stop mirroring"). Deleting a mirror's source column does the same to every
mirror of it (T638, in the deletion's undo step): the mirrors keep their values as plain data rather than a formula
that cannot run; undo brings the source and the relationship back.

**Sorting and filtering a mirror (T821, Argos's choice, not measured).** A mirror has the rows of its source and no
order of its own. Sort Worksheet, Sort Range, Sort Columns, the nested sort and Filter rows (in place) are refused
when they would move the rows of a mirror and not those of its source, in the window, `argos analyze sort` / `filter`
and the MCP tools alike; nothing changes and the message names the source sheet to sort instead, or Stop Mirroring. That
holds for a whole mirror sheet and for one mirror column in a sheet of the user's own; the user's columns beside it can
be sorted as a range without it, and the kept rows can be copied to a new sheet. A mirror in the same sheet as its
source goes along with it. Before this the mirror stood in another order than its source until the source was next
edited. Hiding rows with a column filter moves none and stays possible.

Any other **calculated column** (Recalculate Auto or Manual) goes along when all the columns its formula reads row by row
are sorted or filtered with it. A cell with a fixed row (`col(A)*[Book2]Sheet1!col(A)[1]`), a statistic of a whole
column or of a calculation over columns (`max(col(A))`, `total(col(A)*2)`), a `%()` substitution and the table of
`lookup` are the same for every row and do not count, so such a column goes along and can be sorted by. Else, for one that reads another sheet row by row, it stays as it is, as its formula says, and so does
what stands in its cells; sorting by it is then refused with a message, for the order would be one it does not show.
Sort Columns, which gives each column an order of its own, leaves a calculated column to follow what it reads.

**New ids (T821, Argos's choice, not measured).** File > Append, opening a window file, duplicating a window or a
sheet and making a book from a template give columns and windows new ids. Whatever names one by id then names the
copy: mirrors, linked cells, what stands in cells, named cells and graphs. References by name in the formulas and
filters of appended workbooks follow a book's new name. A duplicated sheet or book goes on following a source that
is not part of the copy; a book from a template forgets a source the template does not hold. Window comments and view
modes come along when a project is appended.

A single stored copy in the file (T639): a live mirror whose source is in the same file is written with no data
(as a book that keeps its data out of the file, T534) and filled from its source when the file is read, also through
a mirror of a mirror, with the numbers in the source's masked rows missing unless masking is disabled, as the
mirror formula reads them (T821, Argos's choice); a mirror that stopped mirroring, or whose source is not in the file (a window file saved
alone), keeps its own values. In memory each mirror still holds a copy. Mirrors made by Copy Columns to do not take
new source columns (only Mirror Sheet's sheets do).

## 13h. Sheet tab names: Sheet Name to Show, Duplicate Without Data (T90, measured 2026-11-16, Origin 2016)

Measured in Origin 2016 by right-clicking a sheet tab (`tools/origin-ref/origin-dialog.ps1 -NoDialog`,
`@RCLICK`/`@CLICK`/`@SHOT`, `re-workspace/scratch/t90`, local only) and copied in `argos_core::sheet_tab`:

- **Insert** and **Add** (T212, Argos's rule, not measured here) make a sheet with columns A(X) and
  B(Y), as File > New > Worksheet does, so that it can be typed into at once (it used to have no
  columns, hence no cells). One undo step ("Insert sheet", "Add sheet").
- A sheet has a short name and a **long name** (`wks.longname$`). Argos keeps it in `Worksheet::long_name`
  (saved in `.argos`; Name and Comments... has a Long Name field).
- Name and Comments also edits plain-text, multiline worksheet comments. OK saves the draft
  with the sheet's names in one undo step. Cancel discards it. The tab tooltip shows the
  names and the nonempty comments. Argos preserves comments when duplicating a sheet or
  replacing its imported data. The editor and tab hover are documented for Origin 2019b
  and earlier. [Origin worksheet Name and Comments](https://docs.originlab.com/quick-help/add-worksheet-comment-name/)
- **Sheet Name to Show** has three items in Origin 2016: Long Name if available, Short Name (ticked for a
  new sheet) and Long Name (the greyed inventory had listed "Both", which Origin 2016 does not have). The
  choice is **per sheet**: Long Name on Sheet1 showed "Potential scan" on its tab and left Sheet2's tab
  "Sheet2" although Sheet2 had a long name. Long Name if available falls back to the short name. Long Name on a
  sheet without a long name shows an **empty tab** (only the tab's outline; measured 2026-12-02, Origin 2016:
  `re-workspace/scratch/t90-empty`, local only); Argos paints it a few spaces wide so it can be clicked, and
  screen readers hear the short name.
  One undo step ("Sheet name to show").
- **Duplicate Without Data** adds the copy after the last sheet, named as a new sheet (the first free
  SheetN: Sheet3 next to Sheet1 and Sheet2), with the long name followed by " 1" ("Potential scan 1"; a
  further copy takes " 2" in Argos), and makes it active. It keeps the columns with their short names,
  designations, long names, units and formulas (`i*2` stayed, the cells were empty). Argos also keeps
  formats, widths, user parameters, conditional and cell formats, and drops values, masks, notes and the
  filter. One undo step ("Duplicate sheet without data").
- The `.opj` writer reports sheet names, tab display choices and comments it cannot represent.
  The `.opj.argos` companion preserves them. Native `.argos` files store the comments directly.
  Older files without this field load with empty comments.
- **Activate This Sheet in All Books in Folder** (T277, Origin 2027's "activate the same sheet in all
  workbooks of a folder"; the release note gives no more, so the rule is Argos's): in every workbook of
  the book's Explorer folder (not its subfolders) that has a sheet of the clicked sheet's name, in any
  case, that sheet becomes the active one. Books without such a sheet are left alone, and the status bar
  says how many changed and how many have no sheet of that name. Like clicking a tab, it is a view change,
  not an undo step.
- **Navigate...** (T93) opens "Navigate Worksheets - Book1" in Origin 2016: a table of the sheets (Index,
  Creation Index, Name with the short name, Columns, Size(KB), Comments, Type "Flat Sheet", Source), the
  active sheet selected, an Actions menu and Apply Reorder (greyed), OK and Close. Argos's window has Index,
  Name, Long Name, Columns, Rows and Comments. The Comments cell previews the first line and shows the
  full saved text on hover. Clicking an index or name picks a sheet, OK or a double click goes to it,
  and Close or Escape closes. Name and Comments is the editing route.
- **Actions (T180; measured in Origin 2016 on 2026-12-02 as T93, re-workspace/scratch/t93-actions, local
  only).** The Actions menu above the list and a row's right-click menu hold the same items, in Origin
  2016's order: Activate | Duplicate, Duplicate Without Data | Clear All Data, Delete | Move Before >, Move
  to Begin, Move to End, Set Current Order as Sheet Order | Move to New Book, Duplicate to New Book. They act
  on the selected sheets, at once (the window stays open and shows the result). A click picks one sheet,
  Ctrl+click adds or removes one (the last stays) and Shift+click selects the run from the last click in
  the shown order. A right-click does not change the selection: the menu acts on the sheets already
  selected (Origin 2016 kept Sheet1 selected after a right-click on Sheet2). Each item is one undo step:
  - Activate is greyed unless one sheet is selected; it goes to the sheet, as OK does.
  - Duplicate adds a copy of each sheet, with its data and new columns, after the last sheet ("Duplicate
    sheets"). A copy takes its sheet's name without the digits at the end and the first free number:
    with Sheet1, Sheet2 and Data, Data's copy is Data1, Sheet2's Sheet3, and Sheet1 plus Sheet2 give
    Sheet3 and Sheet4 in that order (`Workbook::copy_name`). The active sheet and the selection stay.
    Duplicate Without Data adds T90's copies after the last sheet the same way (Sheet2 gave Sheet5 next
    to Sheet1 to Sheet4); the active sheet stays.
  - Clear All Data empties the sheets' columns at once, without a question, keeping columns, labels and
    formulas ("Clear worksheet data"). As Clear Worksheet, it leaves a column that recalculates by itself, a
    mirror too, to its sources: emptied, it would stay empty until one of them changed (T821, Argos's choice).
  - Delete asks "Do you want to delete the selected worksheets?" (Yes, No; Escape is No), then removes
    the sheets and their columns from plots ("Delete sheets"). The active sheet stays active when it is
    kept. Origin 2016 then asks a second time ("Are you sure you want to delete the sheet?", OK and
    Cancel); Argos asks once. Delete stays enabled with every sheet selected: Origin then deletes the
    workbook, its window closes, and Argos does the same (one undo step, "Delete window").
  - Move Before lists the sheets as "1 Sheet1", "2 Sheet2", ...; choosing one puts the selected sheets,
    together and in their order, right before it. A selected sheet and the sheet right after the
    selection are greyed, since moving before them changes nothing (with Sheet2 of three selected, only
    "1 Sheet1" is enabled). Move to Begin and Move to End put the selected sheets first or last, in their
    order, and are greyed when the sheets already are there (Move to Begin for Sheet1; both with every
    sheet selected). The moved sheets stay selected ("Move worksheets"); Creation Index does not change in
    Origin. Origin 2016 has no Move to Behind.
  - Set Current Order as Sheet Order is Apply Reorder; it is always enabled, as Origin's, and does
    nothing when the shown order is the sheet order.
  - Move to New Book (T184) moves the sheets, in their order, to one new workbook with the old one's long
    name ("Move sheets to new book"); their columns keep their identities, so graphs of them still plot
    them. Argos greys it when every sheet is selected (Origin 2016 leaves it enabled). Duplicate to New
    Book copies the sheets with their data and new columns into one new workbook ("Duplicate sheets to
    new book").
  - Argos's, after later Origins' help (not in Origin 2016's menu): Move to Book lists the project's
    other workbooks (T191, Origin's Move to Selected Book): the sheets go after that workbook's last
    sheet, the first of them active; a name the workbook already has gets the next free number (`Sheet1`
    becomes `Sheet11`). Columns keep their identities, so graphs follow; greyed when every sheet is
    selected ("Move sheets to book"). Exclude from Plotting dialogs (T184) marks the sheets
    (`Worksheet::exclude_from_plotting`), ticked when all are marked; again clears it. Plot Setup and
    Layer Contents then do not list the sheets' columns; plots already made stay. The `.opj` written here
    does not hold the mark (its save warns).
  - Not done: Origin's Excel-export exclusion.
    [Origin Navigate Worksheets](https://docs.originlab.com/origin-help/nav-wks-dialog/)
- The sheet tab's Duplicate (T93, measured in Origin 2016 on 2026-12-02) also adds the copy after the
  last sheet with the name of `Workbook::copy_name` (Sheet1 of Sheet1, Sheet2, Data gave Sheet3), and the
  copy becomes the active sheet ("Duplicate sheet").
- Clicking a Navigate Worksheets header in Argos previews its ascending order. Click it again for
  descending order. Index refers to the workbook order before applying. Apply Reorder commits the
  displayed permutation in one undo step and keeps the active worksheet. Equal values keep their
  workbook order. Finish any other open dialog before applying the reorder, since it may refer to
  the original sheet indices. Origin 2016's unsorted capture shows the disabled Apply Reorder
  button. The documentation describes sorting by headers and committing the current order.
  [Origin Navigate Worksheets](https://docs.originlab.com/origin-help/nav-wks-dialog/)

## 13i. Worksheet corner menu (T92, measured 2026-11-16, Origin 2016)

Right-clicking the corner above the row numbers in Origin 2016 gives a short menu (Save Template As...,
View, Add New Sheet, Add Graph..., and more behind the chevron). Its **View** submenu, expanded, lists
the switches (screenshots `re-workspace/scratch/t92`, local only): Long Name, Units, Comments,
Parameters, Sampling Interval, Sparklines, Filter, F(x)= (Ctrl+Shift+U), Categories | Row Labels for
Column Label Rows | Column Header, Row Header | Column Grid, Row Grid, Page Break Preview Lines. On a new
sheet Long Name, Units, Comments, F(x)=, Row Labels, both headers and both grids are ticked. (The greyed
inventory had listed Row Labels for Column Label Rows as a submenu of the label rows; in Origin 2016 it is
one switch, the titles left of the label rows.)

Argos's corner menu is that list (`argos_core::sheet_view`, saved per sheet in `.argos`, as Origin's scope
is measured below): Long Name, Units, Comments and F(x)= hide or show their
label row; Row Labels hides the row titles; Column Grid and Row Grid the vertical and horizontal lines
between data cells. One undo step each ("Worksheet view"). Grey: Parameters (Origin's system rows).
Sparklines (T175), Categories (T187), Page Break Preview Lines (T228) and Filter (below) work. User parameter
rows show whenever a column has one. The `.opj` written here does not hold the switches (the save warning
names the sheets).

**The switches are per sheet (T92, measured 2026-12-24).** A book with two sheets; on Sheet1 the corner menu
turned on Filter and Categories and off Comments, Column Header, Row Header, Column Grid and Row Grid (one
run or several). Origin C's `Grid` (`IsHeadersShown`, `IsGridLinesShown`, `IsLabelsShown`) then read the
new state on Sheet1 only: Sheet2 of the same book, a sheet added afterwards and a new book had the defaults
(`re-workspace/scratch/t92-corner` dump.txt, dump2.txt, dump3.txt). Argos keeps every switch in the sheet.

**Filter row (T92, measured 2026-12-24).** The switch only shows or hides a label row; it does not add,
remove or apply a filter. Measured with `Column::SetFilter` (command type) and the screen
(ph, pi, pj .lines.txt and .out.txt, r4-filter.png, r5-filtered.png, r5-removed.png):

- The row is below F(x)= and three label rows high (48 pixels to 16). Without a filter its cells are empty.
- A filtered column's cell shows its condition as typed, wrapped and centred; while the filter is disabled
  it is `(OFF)` and the condition. After the filter is removed the cell is empty and the row stays.
- Adding a filter to a column that had none shows the row, also when it had been switched off. Editing a
  condition, running the filter again, disabling, enabling and removing leave a hidden row hidden. Hiding
  the row leaves the filter, and its hidden rows, in force.
- The column head of a filtered column has a funnel, green, or grey while disabled.

Argos has one filter per sheet, a condition that may name several columns. The Filter row shows it under
each column it reads with `col()` or `wcol()`, or under the first column when it reads none (Argos's choice);
a sheet that had no filter shows the row when one is added. The cell can be selected and copied, not edited
(change the condition in Column > Filter > Add or Remove Filter). Argos does not draw the funnel in the
column head. The layout export and printing of a sheet do not include the row.

**Column Header and Row Header (T92).** Origin's View-tab illustration distinguishes the
top short-name band from the left gutter containing the label titles and data row numbers.
Argos's Column Header switch collapses the top band, and Row Header collapses the gutter.
The label cells and data cells remain in the grid. Row Labels controls the label titles
when the gutter is visible. These switches default to on in older projects, are saved per
sheet, and each creates one undo step. When the corner is hidden, the sheet tab's View
submenu offers both switches. The recovery menu and exact geometry are Argos choices.
[Origin Worksheet Properties View tab](https://docs.originlab.com/origin-help/wksproperties-dialog-view-tab/)

**Sampling Interval row (T94, measured 2026-11-16):** after `colint` gave B x0 = 0, inc =
0.5, units s, Origin 2016 showed a "Sampling Interval" label row on its own (the switch turned on), below
F(x)=, with "0.5 (s)" in B (the increment and the units in parentheses) and empty cells in A and C; the
corner switch hides it again. The column heads also changed: B became "B(Y#)" with a small icon, A "A(X1)"
and C "C(Y1)" (designation numbers appear once a column has its own X).

Argos shows the row after F(x)= when the sheet has a sampling interval. The corner switch
saves an explicit show or hide choice per sheet and supports Undo and Redo. Legacy sheets use
automatic visibility. A row explicitly shown on a sheet without intervals has empty cells.
Zero-start intervals display the increment with optional units as in the measured case.
[Origin's metadata guide](https://docs.originlab.com/labtalk/guide/accessing-metadata/)
describes the read-only row and its offset and increment. Argos displays nonzero starts in
the single-line form `x0 = 2, dx = 0.5 (s)` and uses round-trippable numeric text. Cells without
an interval are empty. The displayed value can be copied. Edit the underlying metadata via
Set Sampling Interval. Column heading icons and print/export support are follow-up work.

**Sparklines (T175, 2026-11-19, not measured).** Origin draws a sparkline, a small graph of a column,
in the Sparklines label row; its column header item Add or Update Sparklines... opens the `sparklines`
X-Function's options. Argos has no dialog and no graph object in the cell:

- Column header > **Add or Update Sparklines...** marks the selected columns (`Column::sparkline`) and
  turns on the sheet's Sparklines row (`SheetView::sparklines`), as one undo step ("Add or Update
  Sparklines").
- The **Sparklines** corner switch shows or hides the row ("Worksheet view"); a new sheet has it off.
  It sits after Sampling Interval.
- In the row, each marked column draws its finite values against their row number as a 1 px line in
  the text colour, from the first value at the left to the last at the right and from the smallest at
  the bottom to the largest at the top, inside a 3 px margin. Long columns are thinned to about one
  point per pixel. Unmarked columns' cells stay empty. The row is 32 px high (twice a text row), Argos's
  choice. The line follows the data as it changes ("Update" needs no action).
- The cells are read-only: editing them does nothing, and Cut, Copy, Paste and Clear on them only say
  that sparklines are drawn from the column's values. Printing and worksheet images leave the row out.
- `.opj` does not hold the marks; the save warning names the sheet when the row is on.

**Page Break Preview Lines (T185, measured in Origin 2016 on 2026-11-30).** The corner and workbook View
menus toggle a solid blue outline around the printed worksheet body and dashed blue lines at the internal
row and column breaks. A single printed page still has an outline. The lines start below the column labels
and to the right of the row headers. Origin drew two-pixel blue strokes at 100%. Changing the active
sheet from portrait to landscape moved the internal cuts. A column cut agreed with the split in the
multipage worksheet PDF.
[Origin Worksheet Properties View](https://docs.originlab.com/origin-help/wksproperties-dialog-view-tab/),
[Origin worksheet PDF export](https://docs.originlab.com/user-guide/publishing-and-export/#as-multipage-pdf-file)

Argos draws the outline around the shown rows and visible columns of the printed table. The dashed cuts
use the project's paper, orientation, margins, and font metrics through the same pagination as Print
and Print Preview (`SheetTable::page_breaks`). The menu item is ticked when enabled. The switch is off
on a new sheet, is saved per sheet, and takes one undo step ("Worksheet view"). The lines appear on screen only.

**Categories row (T187, list format measured in Origin 2016 on 2026-11-30).** The worksheet corner's
Categories switch shows a read-only label row. A categorical column shows its distinct values in
first-appearance order, separated by spaces. Double quotes enclose values containing whitespace. Other
columns have an empty label. The switch is off on a new sheet, is saved per sheet, and takes one undo step
("Worksheet view"). Copy returns the label text. Typing or pasting into the cell shows a read-only message.

Origin 2016 showed `Zulu "Alpha group" Beta Delta` in the explicit list for a column populated in that
order, with a repeat and a missing cell. Origin's automatic mode displays the sort status. Double-clicking
a Categories cell opens Origin's editor, where the user can change the order or manage a custom list.
[Origin Categories label row](https://docs.originlab.com/origin-help/wksheaderrow-datasupportdisplay/#categories),
[Origin Categories tab](https://docs.originlab.com/origin-help/colproperties-dialog-categories-tab/)

**Graph sheets (T190, 2026-11-20, not measured).** A sheet tab's right-click Add Graph as Sheet... opens a
list of the project's graphs; OK adds a sheet after the last one, named after the graph (`Graph1`, then
`Graph12`, ... when the name is taken), that shows that graph in place of the grid, live and as its window
does (clicks, menus and edits act on the graph), one undo step ("Add Graph as Sheet"). The graph window stays
in the project (Origin embeds the graph; that was not measured, so Argos keeps both). Deleting the graph
leaves the sheet with a note. The sheet has no columns; it is saved in `.argos` (the sheet's `graph_sheet`,
following the graph's id on Append), dropped from workbook templates, and left out of an `.opj` with a
warning (as Notes sheets are).

**Graphs in cells (T194, 2026-11-20, not measured).** A data cell's right-click Insert Graph... opens the list
of the project's graphs; OK puts that graph in the cell, one undo step ("Insert Graph"). The cell shows a
picture of the graph fitted into it on white (drawn again whenever the project changes); a double click
opens the graph window instead of editing the cell. One graph per cell (inserting again replaces it); the
cell's Remove Graph takes it out ("Remove Graph"). The graph follows its column when columns get new ids
and goes with a deleted column; it is saved in `.argos` (the sheet's `cell_graphs`), dropped from workbook
templates, not written to `.opj`, and not printed or exported with the sheet. The row number's Insert Graph...:
T205 below. Origin's sizing and embedding were not measured.

**Sparklines in cells (T200, 2026-11-20, not measured).** A data cell's right-click Insert Sparklines...
lists the numeric columns of the cell's sheet (the cell's own column first chosen); OK makes the cell draw
that column's values as a small line on white, as the Sparklines row does (T175: finite values, first to
last, filling the cell), one undo step ("Insert Sparklines"). One sparkline per cell; Remove Sparkline
takes it out. It follows both columns when they get new ids and goes when either is deleted; saved in
`.argos` (the sheet's `cell_sparklines`), not written to `.opj`, not printed. Origin's dialog (it can make
several at once and pick rows) was not measured.

**Pictures in cells (T202, 2026-11-20, not measured).** A data cell's right-click Insert Images from Files...
opens the system file picker for one picture file (PNG, JPEG, GIF or BMP, the formats of the layout page's
picture import, one filter); the picture is kept in the project (the sheet's `cell_images`, base64 text in
`project.json`, so window files and templates carry it too) as PNG: a PNG keeps its bytes, the others are
decoded and stored as PNG (2026-12-31, T202). It is drawn fitted into the cell on white, one undo step ("Insert
Image"). A file that cannot be read or is no picture is refused with a status message that names it. One
picture per cell; the dialog takes one file. Remove Image takes it out ("Remove Image"). It
follows its column when columns get new ids and goes with a deleted column; it is not written to `.opj`
and not printed. Origin also reads other formats (TIF and more) and its sizing options were not measured;
Argos does not read them here.

**Arrows in cells and the row number's Insert Graph (T205, 2026-11-20, not measured).** A data cell's
right-click Insert Arrow > Arrow draws a black arrow across the cell from left to right (head at the right
end); Double Arrow puts heads at both ends; one undo step ("Insert Arrow"). One arrow per cell (inserting
again replaces it); Remove Arrow takes it out. It follows its column like the other cell objects, is
saved in `.argos` (the sheet's `cell_arrows`), not written to `.opj` and not printed. A row number's
right-click Insert Graph... puts the picked graph in that row's first visible cell (as a data cell's Insert
Graph..., T194). Origin's arrow direction, style and row behaviour were not measured.

**Rows that move (T821, 2026-12-24, Argos's choice, not measured).** Graphs, sparklines, pictures and arrows in cells
move with their rows as notes, cell links and cell formulas do: when rows are inserted, deleted, sorted, reversed or
filtered in place, and only in the columns whose rows move. What stood in a deleted or filtered-out cell goes with it.
In a calculated column or a mirror they go where the value goes that they stand beside. Where a formula fills only some
rows, what stands at the user's own values in the other rows stays with them, and what stood at a value that leaves the
filled rows goes, as in a deleted row. One place moves them all
(`cell_rows.rs`), and it is part of the edit's undo step. Before this they kept their row number and ended up beside
other data.

## 13j0. Cell links: Paste Link, Paste Link Transpose, Remove Links (T211, 2026-11-20, not measured)

Model and reasons: [ADR 0014](../adr/0014-cell-links.md). Origin's link storage and paste rules were not
measured. In a workbook, Edit > Paste Link (Ctrl+Alt+V) and Paste Link Transpose (also on a data cell's
right-click menu) link cells to the block last copied in Argos (Copy; a Cut leaves nothing to link to):
from the clicked cell down and right, cell for cell, or with rows and columns swapped for Transpose. A
linked cell takes its source's value at once and whenever the source changes, inside the same undo step
(numbers exactly, text as text, a missing value as an empty cell); plots, formulas and analysis see the
value. Cells past the sheet's last column and cells of formula columns are left out (the status line says
how many). Remove Links (Edit menu, data cell, column header) drops the links of the selected cells and
keeps their values; typing into a linked cell replaces its value and ends its link. A linked cell shows a
small blue corner at its bottom left. Links follow their columns through re-ids and go with a deleted
column; a sheet copied on its own (Duplicate) loses them.

**Rows that move** (2026-12-23, Argos's choice, not measured). Inserting, deleting, sorting, reversing and
filtering rows in place moves a linked cell together with its link, as it moves notes and cell formulas; the
link of a deleted or filtered-out row goes. The link also stays with its source cell when the source's rows
move, whatever sheet they are on. A source in a calculated column or a mirror has no rows of its own: it
follows the columns its formula reads row by row (13g-1) when they all moved in the same way, else it keeps its row
number; so does the user's own value below the rows that a formula fills. For a
formula with the row number `i` or the order of the whole column (`cumsum`, `diff`) that can be another value after
a sort, as such a value belongs to its row number and not to its inputs. When
the source cell or column is deleted, the link ends, the linked cell keeps its last value, and the status line
says "n link(s) ended". Whatever writes into a linked cell ends its link and stays: typing, Paste, Cut,
Clear, Fill, Replace, Set Column Values, Clear Worksheet, Re-Import (13l), moving a data point on a graph; also where
the new value is the one the cell shows already (T821). A new type or format of the column is no writing. Clear Worksheet
leaves calculated columns alone, with the links and formulas in them. All of it is one undo step with the edit. Links in
older files open unchanged, except in a cell that has a formula too (Paste Link once left it there): the formula's value
was the one shown, so the link goes on opening.

**Texts** (T821, Argos's choice, not measured). A linked text arrives as the same text in a Text column. In a Text &
Numeric column a number in its ordinary spelling is that number: a sign, digits and a decimal point, whatever the
trailing zeros and the count of digits (`5`, `2.50`, `-.5`, `12.3333333333`), also every finite number with an exponent
and without needless leading zeros, signed or not and in either letter case (`1e-05`, `1.5E7`, `1E15`, `1e5`), as when
it is typed. A date column also reads a date or a time. Any other text stays the same text, also one that reads as a
number or as nothing (`007`, `007e2`, ` 7`, `nan`, `inf`), and calculations read it as missing. How the column shows
numbers has no part in this: General, decimals and Scientific give the same results. Only dates and times depend on the
format, so a linked date written as text is a text again once its column shows no dates.
A number shows as the column writes numbers (`2.50` as `2.5` in General). In a Numeric column a text is read as a number,
as if typed.

**Links to linked cells** (T821, Argos's choice, not measured). A chain of links is right after the same edit, however
long it is and in whatever order its links were made, also where calculated columns, mirrors, cell formulas or
recalculating analyses lie between, and a value takes the type of each column on the way. Linked cells that go round in a
circle take nothing: they keep the values they had before the edit, so nothing counts up, and the cells that only
read from the circle follow it. Where circles share cells, only as many cells keep their values as it takes to open
all of them, and the others follow what they read. Writing into the circle opens it. The same holds for cell formulas that read themselves,
also through calculated columns (A1 `=B1+1` where B is `col(A)*2`): A1 keeps the value it had when the formula was
entered. A circle is one of cells, not of columns: a link in A5 to the running sum of A in row 4 is none. Only a circle
through a recalculating analysis can be taken for one where there is none, for Argos takes each result cell of an
analysis to need its whole source.

They are saved in `.argos` (the sheet's
`cell_links`); `.opj` and other exports write the values. A graph's Paste Link is a text or table
linked to the cells (T756, graphing.md 17.11b).

## 13j0a. Insert Variables... of a data cell (T820, 2026-12-24, from Origin's documentation, not measured)

**Documented** (OriginLab's Insert Variables page and a worksheet tutorial): right-clicking a cell offers Insert
Variables; its window lists workbook information, variables of the imported file, the project's name and path, and a
sheet's or column's name or index; with the tick Insert as Link the cell follows the variable, without it the cell
gets a fixed text or value. **Missing in Argos:** Insert as Link, because the text that Origin puts into the cell is not
known, and the variables from a file's header, which Argos does not keep as such. A cell that follows another one has
Paste Link (13j0) and cell formulas (13u).

Everything below is **Argos's choice**.

**The window** is named after the clicked cell (`Insert Variables - [Book1]Sheet1!B3`; long book, sheet and column
names are cut there) and lists names and values in groups. A fact without a value is not listed.

| Group | Entries |
|---|---|
| Project | Project Name (the file's name without its extension), Project Path (the whole path); only for a saved project |
| Workbook | Short Name, Long Name, Comments |
| Sheet | Sheet Name, Sheet Index (from 1), Long Name, Comments |
| Column | Short Name, Column Index (from 1), Long Name, Units, Comments |
| Imported File | File Name (after the last `/` or `\`), File Path, Importer; only for an imported workbook |
| Names | the workbook's named single cells that hold a value, without the cell itself; no ranges and blocks |

The list follows the project while the window is open. It shows the first line of a longer text, the tooltip shows
more of it: at most 20 lines and 1,500 characters. Below it stand the text or number that will be replaced, whether the
cell's formula or link goes, whether the grid shows the cell at all (outside the column's data range it is blank, and a
graph, picture or sparkline in the cell covers the value), and the remarks on the column's type and on .opj files
(below). The room for the remarks is always kept, so the list does not move when an entry is chosen. Insert or a double
click on an entry writes it, closes the window and is one undo step, "Insert Variable". Only the clicked cell changes,
also inside a larger selection. The menu entry is grey, with the reason, in a column calculated from a formula or by an
analysis that recalculates; in a column that becomes one while the window is open, Insert is grey and the window says
why. Escape closes the window, but first an open menu or a cell being edited, and not under a question.

**What the list shows is what the cell gets**, and no other value of the column changes:

- A text goes in as that text: line breaks stay, a text that begins with `=` makes no formula, and `007`, `1e5`, `nan`
  or `inf` do not become numbers. Only a text that the column would show with the same characters as a number goes in
  as the number (`2024` in a General column, not in one with two decimals).
- A Numeric column that gets a text becomes Text & Numeric. Its numbers keep every bit, its format, masks and notes
  stay, and calculations and plots read the text as missing. The window says so before, because point colours taken
  from a column mean something else then: numbers count as colour numbers only in a Numeric column. A linked cell or
  formula cell of the same column that gives a text, which the Numeric column could not show, shows it from then on.
- An index or a named number goes in with all its digits, and the column's format shows it. In a date, time, month or
  weekday column it goes in as text; it would show as some date. In a Text column everything is text.
- A named date goes as the day into another date column, which shows it in its own format, and the list shows it so.
  Into any other column it goes as the text it shows; the day number would mean nothing. Times, months and weekdays
  work in the same way.
- A link or formula of the cell ends. A row past the column's end lengthens the column with missing values.

The result is an ordinary cell value: `.argos` files, copy, sorting and older versions need nothing new. **An .opj file**
has two older limits that this list makes easy to meet, so the window names them unless the project is an `.argos`
file:

- A cell holds at most 252 bytes of text in Windows-1252. With a longer one, for example a long comment, saving leaves
  the .opj as it is and writes the project only to the companion `.opj.argos`. The save says so too.
- Argos writes a date, time, month or weekday format to the .opj only for an X or Y column of numbers alone. When such a
  column gets a text, Origin shows its other numbers without the format, a date as its day number. The companion keeps
  the format, and the save warns. A numeric display is written for a column with text too (opj-format.md 13.4).

Project Path and File Path write a folder of this computer into the data, which goes along when the project is given to
others.

## 13j. Find in Project (T95, measured 2026-11-16, Origin 2016)

Edit > Find in Project... (F3; "Find in Project" on a graph's Edit menu) opens Origin's **Find** window
(screenshots `re-workspace/scratch/t95`, local only): Current Path, Find What, Within (Entire Project), Case
Sensitive, Match Whole Word, Allow Wildcards (* and ?), Types to be Included > Metadata: Folder, Graph,
Book, Sheet, Column, Notes and Select..., then Data in Cells (1st Matched in Column), Text Objects on
Graphs, Notes Content; a result list (No., Range, Element, Attribute, Folder) and "Found: N". Defaults
(Select Metadata): Folder with Name and Comments; Graph, Book, Sheet and Notes with Long Name, Short
Name and Comments; Column with Long Name, Short Name, Comments, Parameters and User Parameters, **not**
Units, F(x), Categories, Sampling
Intervals, Filters, Info Variables; Data in Cells off, Text Objects on Graphs on. Origin keeps the settings
between sessions.

Measured hits (book with B "Current density", mA; a line graph of B): "density" gave
`[Graph1]Layer1!YL` Graph / Axis Title, `[Graph1]Layer1!Legend` Graph / Legend and
`[Book1]Sheet1!B"Current density"` Column / Long Name (text objects as drawn); "Graph" gave `[Graph1]`
Graph / Short Name; "30" with Data in Cells gave column B once, attribute Data Cells.

**Select Metadata and the rows (measured 2026-12-23, Origin 2016, `re-workspace/scratch/t95-t100`, local
only).** The window has a group per type: Folder (Name, Comments, Info Variables), Graph (Long Name, Short
Name, Comments), Book and Sheet (Long Name, Short Name, Comments, Info Variables), Notes (Short Name, Long
Name, Comments) and Column (Long Name, Short Name, Comments, Units, F(x), Categories; Parameters, User
Parameters, Sampling Intervals, Filters, Info Variables), then Select All, Clear All, OK, Cancel. A
type's own box is mixed when some of its boxes are ticked. Info Variables boxes start clear.

- A folder's **info variables** (its User Tree) match on the **value** only: the node's name, its label and
  the section's name find nothing. The row is Range `/UNTITLED/SubF/`, Element Folder, Attribute
  `Info Variables : <node name>`, Folder `SubF`. Books, sheets and columns write the attribute the same way.
- A **sheet** row's Range ends with `!` (`[Book1]Sheet1!`), Element Sheet, Attribute Comments.
- Rows come in the order folder, book, sheet, columns; Comments before Info Variables.
- **Categories** matches the text of a categorical column's Categories label row (a nominal column hit; an
  ordinal column whose row showed "Unsorted" did not).
- **Sampling Intervals** matches the units, x0 and increment of the sampling, not its long name; one row
  per column, attribute Sampling Interval. The sampling's long name is an info variable (XLONGNAME).
- **Filters** gave attribute Filter for a column filtered on `x>zqf` (one case).
- A double-click on a **folder** hit makes that folder active. On a **data cell** hit it brings the book
  forward; the sheet is not scrolled and nothing is selected.

Argos (`crate::project_find` in the app, window `dialogs/find_project.rs`) searches supported window
types and their contents, with the Select Metadata window as above. Greyed, because Argos has nothing to
search there: Info Variables of books, sheets and columns, Parameters (it has no built-in parameter rows)
and Filters (its row filter belongs to a sheet). Info Variables of a folder searches the User Tree's
values; Sampling Intervals searches the Sampling Interval label row's text; Categories the Categories
row's. Graph, book and Notes Comments are the window's (Window Properties). Axis titles are searched as
drawn (`argos_plot::axis_title`), legends with `%(n)` replaced by the plots' names, text labels by their
text. The window stays open and keeps its settings for the session.

**Activating a hit (measured 2026-12-02, Origin 2016, `re-workspace/scratch/t95-find-rest`, local only):** a
single click on a result only selects its row: with Book1 active, clicking the `[Graph1]Layer1!YL` hit left
Book1 active (`%H`, `page.name$`). A double-click goes to the hit: the same row made Graph1 the active window;
with Graph1 active, double-clicking the `[Book1]Sheet1!B"Current density"` hit made Book1 active, and in a book
whose Sheet2 was active it switched to Sheet1 (`wks.name$`). It selects nothing in the sheet (no column is
highlighted; `wks.c1`, `wks.c2` unchanged), and the Find window stays open. Argos does the same: a click
selects the row, a double-click brings the window forward (folders, sheets, cell notes and Notes windows as
before), and a column or data-cell hit shows its sheet without selecting anything.

The archived Origin 2016 Find capture shows Notes metadata and Notes Content checked separately.
Argos's **Notes** switch searches window short names, long names and comments. **Notes Content**
searches Notes window bodies, cell notes and sticky notes. Each matching cell note has its own range
with the cell address, such as `[Book1]Sheet1!B3`. Activating it opens the worksheet and selects the
cell when visible. Both switches start checked and respect Within. The documented content scope
includes Notes windows and cell notes. [OriginLab's Find guide](https://docs.originlab.com/origin-help/finding-project/)

Within defaults to **Entire Project**, as seen in the Origin 2016 capture. **Active Folder**
restricts the search to books and graphs in the selected Project Explorer folder.
**Active Folder and Subfolders** includes windows below that folder. These two scopes
follow the [Origin Find documentation](https://docs.originlab.com/origin-help/finding-project/#within).
Current Path shows the Explorer folder. The scope choice stays selected for the session,
and each Find uses the folder and membership at the time of the search. Argos uses a window's
own folder for its results and treats windows without explicit membership as root windows.
Clicking a hit that View Windows hides first activates the window's folder so the result
can be shown.

The archived Origin 2016 results show Folder after Attribute, with the root's short name
`UNTITLED` in graph, legend, column and data cell rows. Argos fills the column with the
containing folder's name for each window and its contents, using the project root for
windows without explicit subfolder membership. For a folder metadata hit, Argos displays
that folder's own name and uses its full path in Range. The archived results measured
root window hits. The nested-folder and folder metadata display rules follow Argos's
Project Explorer membership.

## 13k. Export > Worksheet as Image (T97, measured 2026-11-16, Origin 2016)

File > Export > Worksheet as Image... is Origin's `expWks` (Image Type AI, BMP, CGM, DXF, EMF, EPS, GIF,
JPG, PCX, PDF, PNG, PSD, TGA, TIF, WMF; Select Sheet(s) Current Sheet / Sheets in Book / Sheets in Folder
/ ... / Specified; File Name(s); Path; Overwrite Existing Auto Rename / Replace / Skip / Ask; Use Tools
Options; Keep Original Size; Image Size and Image Settings). Measured from LabTalk
(`re-workspace/scratch/t97`, local only): the picture of a sheet holds the **label rows filled light
yellow** (long name and units centred) and the **cells** (numbers right-aligned), **without** the column
heads, the row numbers or grid lines, and runs down all the sheet's rows (691 x 1863 px for three columns
of the default 32-row sheet, about 300 dpi). With no file name the script wrote ".png"; a token such as
`<short>` in the name was not replaced.

Argos: one picture of the active sheet (its data rows, not empty spare rows), drawn from the printed table
(`argos_core::sheet_print`) with the heads, row numbers and grid left out (`argos_plot::sheet_image_svg`).
The save window offers PNG (300 dpi), PDF and SVG; the name defaults to `<book long name or name>_<sheet>.png`
in the project's folder (Argos's choice). The raster-format follow-up below adds JPEG, TIFF, BMP, GIF,
TGA, PCX and PSD. Section 13k.2 adds EPS and EMF.

### 13k.1 Additional worksheet raster formats (2026-11-17)

The existing 2016 expWks list above and the [official expWks reference](https://docs.originlab.com/x-function/ref/expwks/)
support the added types. File filters and extension dispatch now expose JPG/JPEG,
TIF/TIFF, BMP, GIF, TGA, PCX and PSD. The new sheet_image_bytes facade routes the
unchanged worksheet SVG through existing graph raster encoders; PNG/PDF/SVG keep
their prior functions. No new Native measurement, COM retry or codec/layout/font
change is claimed. SVG remains an existing Argos addition to the measured list.

Defaults are explicit Argos choices: fixed300dpi in the App, graph RasterOptions
defaults (24-bit colour, JPEG quality90, TIFF LZW), opaque formats flattened onto
white, palette GIF and flattened RGB PSD without editable layers. Resolution is
written where the existing encoder supports it. The existing400M-pixel cap applies
before allocation. Side caps are30,000 for PSD,65,535 for JPEG/GIF/TGA and a common
conservative65,534 for PCX (its even padded plane-row length must fit u16). Invalid
resolution or unsupported formats return errors before a target file is written.
App extensions are case-insensitive, aliases retain the requested path, and a
missing extension still adds .png. Unknown vector formats stay unsupported.

Original worksheet layout, labels/styles, file-name/folder default and overwrite
behavior remain. (Values outside a column's Begin/End range were still drawn here until 13k.5 measured that
Origin leaves them blank.)
### 13k.2 EPS and EMF worksheet export (2026-11-21)

The worksheet image save dialog also offers Encapsulated PostScript and Enhanced
Metafile. Both writers receive the same worksheet scene used by SVG, with its
labels, cells and original size in points. EPS uses the existing PostScript font
mapping, which substitutes unsupported characters. EMF stores text in UTF-16.
The list and layout of the original images were measured in 13k. This follow-up
implements the two file types documented by [Origin's expWks reference](https://docs.originlab.com/x-function/ref/expwks/).

Remaining export types are AI, CGM, DXF and WMF. Multi-sheet export and size,
depth, quality, compression and overwrite controls are also open.

### 13k.3 Export area (2026-11-29)

**Export Area** starts at **Whole**. **Selection** exports the data cells selected when the
dialog opened. The image shows the visible cells in worksheet order, including nonadjacent
column selections, with their source formatting. Both areas support the same raster and
vector formats. Origin documents Whole, Selection and Visible. Argos's selection layout uses
the existing worksheet print metrics. Visible area and Begin/End were measured in 13k.5.
[OriginLab's Export Area reference](https://docs.originlab.com/x-function/ref/details-of-treenodes-in-export-worksheet/)

### 13k.4 Sheets in Book and Overwrite Existing (T97, measured 2026-12-08, Origin 2016)

Measured with `expWks` from LabTalk (`re-workspace/scratch/t97b`, local only) on a book with two sheets. Select
Sheet(s) **Sheets in Book** (`export:=book`) writes every sheet of the book in order under the one File Name; a name
that is already taken is handled by **Overwrite Existing**: Auto Rename (`overwrite:=rename`) appends the first free
number to the stem (`pic.png`, `pic1.png`; a second run `pic2.png`, `pic3.png`; with no name `.png`, `1.png`),
Replace (`replace`) overwrites, so the file ends with the last sheet's picture, Skip (`skip`) keeps the first. The
default Ask (`ask`) stops at a question. Specified (`export:=specified pages:="[Assay]Second"`) writes the named sheet.

Argos: these choices are part of the window of 13k.5, which replaced the first one (a save window with only
**Current Sheet** and **Sheets in Book**). The numbering Auto Rename follows is stated there; `pic`, `pic1` above is
the case of a name ending in no digit.

### 13k.5 The window, Visible area, sheet choices, Auto Rename and Image Size (T97, measured 2026-12-22, Origin)

Measured with `expWks` from LabTalk through the Origin pool, the window itself and a visible sheet window through
`origin-dialog.ps1` (`re-workspace/scratch/t97-export`, local only). `expWks.OXF` and `OriginC/OriginLab/GraphicalExport.c`
were read to find what to measure.

**The window** (title "As Image File: expWks"), from the top: Image Type (Adobe Illustrator, Bitmap, Computer Graphics
Metafile, AutoCAD Drawing Interchange, Enhanced MetaFile, Encapsulated Postscript, GIF, JPEG, Zsoft PC Paintbrush, PDF,
PNG, Adobe Photoshop, Truevision Targa, Tag Image File, Windows MetaFile; factory default EPS), Select Sheet(s)
(Current Sheet, Sheets in Book, Sheets in Folder, Sheets in Folder(Recursive), Sheets in Project, Specified),
Worksheets (the list; editable with a browse button only for Specified), File Name(s) (`<long name>`, `<short name>`,
`<sheet name>`, `Wks##`, `Wks<pound>#`; default `<long name>`), Path, Overwrite Existing (Auto Rename, Replace, Skip,
Ask; default Ask), then the collapsed groups:

- **Export Settings**: Clip Border Width (0, 5, 10, 15, 20; shows 5) and Export Area (Visible, Whole, Selection;
  default **Whole**).
- **Image Size**: Original Page Size, Clipped Page Size (both read only), Specify Size in: (inch, cm, pixel, page
  ratio), Rescaling (Width, Height), Fit Width and Fit Height (each with Auto, ticked; the side that follows is read
  only), Pixel Size.
- **Image Settings**, per type: DPI Resolution (default 300), Color Depth (PNG, GIF, TIF, BMP, PCX, PSD, TGA default
  **256 Colors**, JPG 24-bit Color; the lists are those of graph export), TIF Color Space (RGB, CMYK, YCbCr) and
  Compression (None, PackBits, LZW; default LZW), JPG Compression (0 to 255, default 0).

Keep Original Size and Use Tools Options are not in the window (`V:0` in the XF). From script, `keepsize:=0` and `1`
gave files of the same size, and `tr.margin` 0 to 3 gave identical files.

**Begin/End.** A column with data range rows 3 to 5 (`set col(B) -b 3; -e 5`) shows only those three values in the
picture, for Whole and for Visible; the other cells are blank, as in the sheet.

**Visible** is every row and column that is at least partly on screen in the sheet window, with the label rows the
sheet shows, also when the sheet is scrolled: a window showing four columns and a sliver of a fifth, rows 1 to 11 (the
last cut off), wrote columns 1 to 5 and rows 1 to 11; scrolled to column E and row 11 it wrote E to I and rows 11 to
21. Three further cases, not used to find the rule, agree (2026-12-23): the window dragged larger (seven columns and a
sliver of H, rows 1 to 22 on screen: A to H, 1 to 22), only Long Name shown (A to H, 1 to 25) and the window
maximized (all 12 columns, rows 1 to 49). Visible with a hidden column was not measured; Selection was not measured
again.

**Hidden label rows** are not drawn, in Visible and in Whole, although they hold text: with Long Name, Units and
Comments typed and `wks.labels(L)` the picture has the Long Name row only, with `wks.labels(LUC)` all three. A shown
label row with no text is drawn blank by Origin (Units, Comments and F(x)= of a new book). Hidden user parameter rows
were not measured.

**Sheets in Folder** takes the books of the active Project Explorer folder, hidden windows included, without its
subfolders; **Recursive** and **Project** add them, a folder's books before its subfolders' (order of the files
written: root books, then Sub, then Sub/Deep). The order of sibling subfolders was not measured (Argos: by name, as
for graphs).

**File names.** `<long name>` is `[book long name, else short name]sheet`, `<short name>` `[Book1]sheet`, `<sheet name>`
the sheet; a run of `#` is the running picture number with that many digits (`Wks##` gives `Wks01`, `#1` gives `11`),
`<pound>` a `#`. A token inside other text was not measured.

**Auto Rename** adds one to the number the name ends in, at most its last five digits, keeping their width
(`Sheet1` to `Sheet2`, `a09` to `a10`, `v2.5` to `v2.6`, `Q199999` to `Q1100000`), and appends `1` to a name that
ends in no digit; it goes on until a name is free (with `m.png` and `m2.png` present: `m1`, `m3`, `m4`). Trailing
spaces are dropped first. Reproduces all 43 stems measured and the four folders with gaps.

**Ask** shows "File Exists!": "Destination file already exists: <path> Would you like to replace the file? Yes: Replace
to All  No: Auto Rename to All", once for the run.

**Image Size** (default PNG of a sheet of 691 x 1863 pixels at 300 dpi; the window says 2.305 x 6.21 inch). The side
that is not given follows the proportions and is **rounded to two decimals in the chosen unit**; page ratio scales both
sides unrounded; the pixels are inches times DPI **cut off**. In pixels the given number is the width whatever the DPI.
With that all 14 cases come out: 4 inch 1200 x 3234 (at 100 dpi 400 x 1078), 4 cm 472 x 1273 (600 dpi 944 x 2546),
1000 px 1000 x 2694 (also at 100 dpi), 100 px 100 x 269, page ratio 50 % 345 x 931 (100 dpi 115 x 310), 100 % 691 x
1863, 200 % 1383 x 3726, DPI 100 230 x 621, DPI 600 1383 x 3726. With Rescaling Width a given height is ignored.
Rescaling **Height** was not measured (from LabTalk `tr1.height` with `tr1.rescaling:=1` closed Origin), and Argos
takes it to mirror Width. JPG Compression 0 writes the same bytes as no setting; 100 and 255 are stronger.

**Argos** (`dialogs::worksheet_image`, `argos_plot::sheet_image_bytes_with`) is that window in that order, with OK and
Cancel. Differences and choices: AI, CGM, DXF and WMF are greyed, SVG is added; Path starts at the project's folder;
Clip Border Width, the CMYK and YCbCr colour spaces and JPG Compression are greyed (Argos writes JPEG at quality 90);
only Clipped Page Size is shown, and it is Argos's picture's own size (its layout is not Origin's: no border, no spare
empty rows, a shown label row without text is left out, so sizes differ from Origin's for the same sheet); Export Area applies to Current Sheet only; the vector
options of EPS and PDF are not offered; a given size scales vector pictures too. A typed extension of the chosen type
is not doubled.

## 13l. Re-Import (T98, measured 2026-11-16, Origin 2016)

File > Import > Re-Import Directly (Ctrl+4) and Re-Import... (workbook File menu; a graph's has none) are
Origin's `reimport` (`dialog` Re-Import Directly / Re-Import by Changing Options; ReImport Selected Range
Only). Measured from LabTalk (`re-workspace/scratch/t98`, local only; `impasc` of x,y,z with three rows,
a comment and units typed on B and B plotted, then the file replaced by x,y,z,w with four rows):

- The values were replaced (four rows) and the graph followed (axes rescaled).
- The book kept its three columns: the file's fourth column was **not** added.
- B kept the comment and units the user typed (the file has none) and its long name from the header.

Argos replaces values and file-supplied labels in the existing columns, keeping their IDs so graphs
continue to use them. The status line reports extra file columns, emptied and added columns and sheets not
read. The whole operation is one undo step ("Re-import").

**Which columns and sheets (T98, measured 2026-12-23** with the Origin pool, `impasc` / `impexcel` /
`reimport`; scripts and outputs `re-workspace/scratch/t98-reimport/out*`, local only). "Before" is what was
typed or added between the import and the re-import.

| Case | Origin |
|---|---|
| Text file 3 → 4 columns | 3 columns, the fourth not added |
| Text file 3 → 4 columns, user columns D (values) and E (Auto formula `col(B)*2`) added | D and E untouched, E recalculated; the file's fourth column goes nowhere |
| Text file 4 → 3 columns, long name, units, comment typed on D | D emptied; **long name cleared**, units and comment stay |
| Text column with Set Values, Recalculate Auto or Manual (or typed in the F(x)= row) | `reimport` returns False, nothing changes |
| Text column with Set Values, Recalculate None | data replaced, the formula text stays |
| Excel file 3 → 4 columns | the fourth column **is added** (designation Y), also over an empty column the user added there |
| Excel file 3 → 2 columns, a user column E and labels typed on C | C emptied, its labels stay; E untouched |
| Excel file gains a sheet (at the end or second) | not added; the sheets of the import are read by name |
| Excel book sheet renamed by the user | filled by position (the k-th sheet read into the k-th sheet) and renamed to the file's name |
| Excel book sheet names swapped | the first becomes `One1` (the name is still held), the second `Two` |
| Excel file loses the third sheet | `reimport` returns False; sheets one and two are read, the third is emptied |
| Excel file renames the second sheet | returns False; only the first sheet is read, the second and third are emptied |
| Excel file renames or loses the **first** sheet (P,Q,R → Z,Q,R; P,Q → Q; P,Q → X,Q; P → Z or New) | returns False; **every** sheet of the import is emptied and keeps its name and columns; nothing is read by position |
| Text file deleted | returns False, data kept |
| Excel file deleted | returns False and the **book's data is emptied** (Argos keeps the data: a deliberate difference) |

**Narrower files, deleted sheets and columns, the user's columns** (same day, `r2/gen.py`, `held.py`, `v.py`,
`i.py` and their `out_b`, `out_h`, `out_v`, `out_i`):

| Case (p,q,r = the file's columns) | Origin |
|---|---|
| Text `delete col(2)`, `col(3)`, `col(1)`, or two of them | the file's columns are written **by position**, and columns are appended up to the count of the import, under the first free short names, designation Y |
| The same, the file having only two columns | the third is appended, empty |
| Excel `delete col`, file of the same width or wider | the same: by position, appended up to the file's width; a narrower file does not make a deleted column up |
| Text 4 → 2 → `col(3)={7,8}` → 2 again | C emptied again: a text file keeps its count of 4 |
| Excel 4 → 2 → `col(3)={7,8}` → 2 (also 5 → 3 → 3 with D) | **the typed values stay**: an Excel file keeps the latest count |
| Excel 4 → 2 → 4 | C and D filled again |
| Excel file loses sheet Q, values typed into Q's first column, re-imported again | emptied again (a lost sheet keeps its count); a column of the user's beyond it stays |
| A sheet of the import deleted (first, middle, last; also with a new sheet in its place) | returns False, **nothing changes** |
| Text book: the imported sheet deleted, another one there | returns False, nothing changes |
| Sheets reordered (`page.reorder`), a new one added | each sheet still gets its own data |
| All columns deleted | returns False (Origin adds one blank column) |
| A user's column inserted between the file's, or swapped or moved among them, nothing deleted | returns True and **writes over it** |
| A user's column first in the first sheet of the import (inserted or moved there) | returns False, nothing changes |
| Excel: the user's columns first in a **later** sheet of the import (inserted or moved there, also empty) | returns True, **steps over them** and writes from the first column of the import |
| A user's column added, then a column of the file's deleted, the user's now among the first N | returns False, nothing changes |
| A column of the file's deleted, then a column added | returns True and writes over the new column |
| A user's column moved first by `colswap` | returns True and writes over it |
| Excel: 5 (or 4, 6, 3) → narrower, then a column of the file's deleted or a user's or emptied column moved first | returns False, nothing changes; deleting an emptied column is not refused |
| Text `delete col(2)`, `reimport` (B made up at the end), then delete A, C or D | returns False, also after further plain re-imports: **a made-up column is not counted as the import's** |
| The same, then delete the made-up B (alone or with A), add a column, or move columns of the import | returns True |
| Excel, the same sequences | as after any import: the made-up column is one of the import's (deleting A is accepted; with a user's column among the first N it is refused) |
| 4 columns, a user's column inserted second, `reimport` (D pushed to the fifth place), then delete the fifth | returns True: a column pushed past the end is the user's |
| The same, then delete B or the inserted column, or move D first | returns False: a written-over column is the import's |
| A column inserted second or fourth and deleted again, no `reimport` in between | returns False, nothing changes |

N is the count of the import. **Known, not matched** (`r3/out*` and `r3/review`, 176 cases, 311 re-imports, compared
value by value with Argos):

- A column of the file's deleted, **then** a column added or inserted (and `colswap` to the front): Origin
  writes over the user's column; Argos refuses, as it cannot tell this from the column added before the
  deletion.
- A column inserted **among** the file's and deleted again: Origin refuses; the book is as it was, and Argos
  reads it.
- Every column deleted: both refuse, but Origin also adds one blank column.
- A lost sheet (`reimport` returns False though it empties the sheets): Argos does the same to the data and
  says so in the status line, as one undo step.

Also in Argos: a copy of a column or a sheet (Duplicate, Duplicate Without Data, a filter to a new sheet), and
a sheet brought from another book, are the user's (not measured in Origin).

Argos records what each import filled (`ImportSource::imported`: each sheet's name, column count, whether it
was left unticked and how many columns of the import's own it holds), marks every column it fills with its
sheet (`Column::imported_sheet`) and the ones a text re-import makes up (`Column::made_up`), which finds
moved sheets and the user's columns (`Project::replace_book_data`, `Project::replace_book_sheets`,
`Project::check_reimport`, `argos_io::import_file_again`). A source saved before this takes every column of
the book as the file's and keeps the long names of the columns it empties. A project that keeps a book's data
out of the file reads it again on opening without refusing, and warns of the sheets and columns the file no
longer has and of the sheets left unticked, which are then empty. Other importers follow the text-file rules (not
measured); CH Instruments files are read by `impASC` in Origin and follow them too.

**Selected Range Only (`sel`).** Origin's X-Function help: it is for imports with Import Structure Only
(impHDF5, impNITDM, impMDF ...), re-reading the selected range. For a text or Excel book `reimport sel:=1`
(no range, `orng:=col(2)`, `orng:=[a]1!(2)[1:2]`) did exactly what `reimport` does. No menu item sets it.
Argos has no structure-only import, so it has nothing to match and no `sel`.

Cell links and cell formulas (T821, Argos's choice, not measured): those in cells that the file fills end, for the
file's values stay, and the status line says how many. The others keep working: a total below the file's last row, a
column of the user's own beside the file's columns, and also those in a column that the file has lost, which is
emptied around them. When the file has grown over such a total, the total ends too, and so does what stands in a
column of the user's that a wider Excel file writes over (measured above). The masks of the columns that the file fills go.
The formula of a column that does not recalculate stays, as in Origin (measured above).

Since 2026-11-29, ASCII, CH Instruments and Excel imports save their reader options with
the workbook source in `.argos`. Re-Import Directly and Auto Refresh reuse them, and older sources
use the reader defaults.

Both commands require an imported source: a book read from one data file by any importer (ASCII, CH
Instruments, Excel, PDF tables and, since 2026-12-08, every other one: JCAMP-DX, WAV, SPC, NetCDF, EDF, ISF, Igor,
MATLAB, SPE, mzXML, TDMS, OPUS, SPSS, FAMOS, KaleidaGraph, MDF, ABF, HEKA, HDF5, SigmaPlot, SAS, CDF, SIE, Prism,
RPC III), read again by the automatic dispatch; a book taken from an Origin project (`.opj`, `.opju`) is not one
file's data and has none.

**Re-Import... (`reimport dialog:=options`, measured 2026-12-23,** `dlg_asc`, `dlg_xl`, `dlg_menu_re`). No file
dialog comes first: the reader's own window opens on the recorded file with the book's settings.

- A text book: "ASCII: impASC". **Import Mode is greyed** at Replace Existing Data; Template Name `<default>`.
- An Excel book: "Excel (XLS, XLSX, XLSM)...: impExcel": Recalculate (Manual, greyed), File Name (read-only),
  File Info And Data Selection, 1st File Import Mode "Replace Existing Data", Multi-File "Start New Books",
  Template Name `<default>`, Use Excel COM Component, ..., Output `[h](One!A:B,Two!A:B)!`, OK, Cancel. For a
  book imported by LabTalk `impexcel` it showed "Invalid page!" with OK disabled, from the menu too.

Argos: for a text, CH Instruments or Excel book the import window (Import ASCII: impASC / Import Excel) opens
on the recorded file with the saved settings (the file dialog only when that file is gone, and for readers
without a window); an Excel book's sheets of the import are ticked. Import Mode shows Replace Existing Data
greyed, and the graph choice is greyed. For impASC that is Origin's; Origin's impExcel leaves 1st File Import
Mode enabled, and Argos greys it there on purpose, since its re-import always replaces. OK reads the file with
the settings shown and replaces the book's data by the rules above (one undo step, "Re-import"), keeping the
new settings. Only the first file of the window's list is used. Data Connector > Change Subset... opens the
same windows.

**Sheets ticked differently in that window** (Argos's choice; Origin not measured). The ticked sheets go into
the sheets of the import by name, then the others into the entries left over, so another sheet ticked in place
of one takes its place. A sheet of the book left unticked keeps its data and is not read by Re-Import Directly
until ticked again; ticked sheets the book has no place for are not read. The status line names both.
The unchecked columns the book saved stay with their sheet's name, also when an earlier sheet is gone from the
file.

**Other importers with several sheets (HDF5, TDMS and the others; T665, Argos's choice, not measured).** When the
names of the fresh sheets no longer match the book's sheets in order (a sheet the file gained or lost), the sheets pair
by name, each fresh sheet going to one entry only; the entries left over take the sheets left over, in order. Not so
for HDF5, whose sheets are named after the datasets: a dataset the file lost is emptied and named in the status line,
and a dataset the book has no sheet for is not read and named too. The unchecked columns the book saved stay with
their sheet, also when the file gained or lost one before it (`ImportSource::exclusions_for`).

## 13m. Folders: View Windows, Window > Folders, folder Properties (T100, measured 2026-11-16, Origin 2016)

Measured with screenshots (`re-workspace/scratch/t100`, local only; Book1 in the root folder, Book2 in a
folder Sub made with `pe_mkdir`/`pe_cd`):

- **View Windows** (the explorer folder's menu; Argos's View menu too) offered None and **Windows in
  Active Folder** (ticked, Origin's default) on the root folder's menu. With it, selecting Sub showed only
  Book2's window (Book1 was hidden), activated Book2 and added " - /Sub/" to the main title; the root
  showed only Book1. The Window menu's window list then listed only the folder's windows.
- **Window > Folders** lists every folder by path ("1 /UNTITLED/", "2 /UNTITLED/Sub/"), the active one
  ticked; picking one makes it the active folder.
- **Properties...** of a folder opens "Folder Properties - Sub": << Previous / Next >> / Window..., tabs
  Properties and User Tree; Name, Comments; Page Info: Type Folder, Size, Contains 1 Windows, Created,
  Modified, Location /UNTITLED/; OK, Cancel, Apply.
- The root folder's menu: Find... F3, Append Project..., Save Project As..., Show All Windows, Hide All
  Windows, New Window, New Folder, View Windows, Send Graphs to PowerPoint..., Slide Show of Graphs...,
  Properties... (Alt+Enter); a subfolder's adds Delete Folder, Rename (F2), Restricted in Viewer.

Argos: `Project::view_windows` (saved in `.argos`, one undo step to change) with None, Windows in Active
Folder (default) and Active Folder and Subfolders (the third as the inventory names it; Origin's root
menu showed two). The workspace draws only the shown windows and the Window menu lists only them; when
the folder changes and the active window is not shown, the folder's most recent window comes forward.
Window > Folders lists the folders as Origin. The main window title adds the active subfolder path
after the project name and unsaved marker, such as ` - /Sub/`. Nested paths include each ancestor
below the root. Selecting the root removes the folder suffix. The title updates when a folder is
selected or renamed. [OriginLab's GUI guide](https://docs.originlab.com/tutorials/origin-gui/)

**Folder Properties (measured 2026-12-23, Origin 2016, `re-workspace/scratch/t95-t100`).**

- Title "Folder Properties - <name>"; the root's is the project's name, its Name field blank and not
  editable, its Location `/`. A subfolder's Location is the parent's path (`/UNTITLED/`).
- Contains counts everything below, `2 Windows, 4 Folders`; a part that is zero is left out, and the whole
  line when both are.
- **<< Previous / Next >>** walk the folders depth first, subfolders in the order they were **made** (not
  the explorer's sorted order); for C, A, A/Z, A/M, B made in that order: root, C, A, Z, M, B. Previous is
  disabled at the root and Next at the last folder. A held-out tree (B, A, A2, A1) agreed.
- **Window...** is enabled when the folder itself holds a window; it closes this window and opens that
  window's Properties.
- **Size** is `<figures><unit> ( N bytes )`; bytes (`0.00 bytes ( 0 bytes )`), KB = 1024 bytes. The
  figures are rounded half up (10,496 bytes, 10.25KB, read `10.3KB`; 1,179,648 read `1.13MB`;
  1,029,120 read `1.01E+03KB`, 1,029,119 `1.00E+03KB`), and their form follows the unrounded value: two decimals below 10 (10,236 bytes read `10.00KB`), one
  below 100 (99.967 reads `100.0KB`), none up to and including 1000 (1,023,488 and 1,024,000 bytes read
  `1000KB`), above it `1.00E+03` (from 1,024,001 bytes). MB starts at 1025 KB, not 1024: 1,048,576 to
  1,049,599 bytes read `1.02E+03KB`, 1,049,600 reads `1.00MB`. Exact byte counts were reached by
  padding a column comment (`re-workspace/scratch/t95-t100/sz`, the ties in `sz2`). The smallest window seen is 8,304 bytes,
  so where bytes become KB is not measured, nor where MB become GB; Argos uses the same 1025 there.
- **Created / Modified** read `M/D/YYYY HH:MM`. `.opj` keeps both in each folder's 32-byte times record
  (f64 day numbers, local time, at byte 16 and 24; a patched file showed them as written); `.opju` folder
  records have the same layout in the sample projects (19 files; not checked against a newer Origin).
- Modified changes when a window in the folder is deleted, added, moved in or moved out, when a folder is
  made in it, and when the folder itself is renamed. It does not change for a window's rename, long name,
  hiding or minimising, cell edits, new sheets or columns, the folder's comments or User Tree, moving,
  renaming or deleting a subfolder, or activation; it never passes to the parent's parent. Origin also
  updates it on loading a project for folders that receive windows.
- A subfolder's menu has **Restricted in Viewer** (a tick; the folder icon gets a lock), for Origin Viewer.
- **User Tree** tab: "Right-click on the node to edit"; root "User Tree", "No User Tree" when empty. Menu
  Rename, Delete, Add Tree, Add Node: on the root only Add Tree is enabled, on a section all four. **Add
  Tree Node**: "Name only supports letters and numbers. First character should be a letter.", Name, Label,
  and for a node Type (Numeric, Text, Branch; Text first chosen).

Argos (`dialogs/folder_props.rs`, `argos_core::folder_info`): all of the above, one undo step per OK or
Apply (Apply greyed until something changes). `Folder::created`, `modified` and `user_tree` are saved in
`.argos` (kept to the millionth of a day); `.opj` keeps the dates (read and written), not the User Tree. Modified is stamped by the history
after an edit that changes the folders or the set of windows; loading does not change it. A renamed folder
is recognised by its place among its siblings, so one edit that both renamed one and added another would
not date the renamed one. **Size differs from Origin's**: it is the bytes of Argos's own description and cell values of
every window below. Projects saved before this have no dates (blank; an
edit that stamps a folder gives it Modified alone, its Created being unknown). A new project is dated by
whoever makes it (window, MCP, command line: `Project::made_now`). Restricted in Viewer is greyed:
there is no viewer.

## 13n. Pivot Table (T124, 2026-11-17; measured against Origin 2016 in T276, 2026-11-21)

Origin facts (X-Function `wpivot`, docs.originlab.com/x-function/ref/wpivot, Origin 2015 SR0 and
later; Origin COM was unavailable on the Windows machine on 2026-11-17, so nothing was measured):
`row` (one or more columns), `col`, `data`; `method` 0 count (default), 1 sum, 2 mean, 3 min, 4 max;
`total` adds a Row Total column (sum across each row), `sum` a Column Total row; `sort_total` 0 row
labels ascending, 1 descending by row totals (default), 2 ascending by row totals, 3 row labels
descending, 4 none; `sort_col` 0 column labels ascending (default), 1 descending, 2 ascending by
column totals, 3 descending by column totals, 4 none; `normalize` 0 none, 1 fraction, 2 percent of
each column's total; `zero` (default 1) shows missing combinations as zeros; `pos` (default 1)
puts each column's value in 0 Long Name, 1 Comments, 2 appended to the Long Name, 3 a user
parameter row; `dir`/`vmode`/`threshold`/`label` merge small values into "Others"; `exrow`/`excol`
add extra values; the output defaults to a new sheet of the input book.

Argos (`crates/core/src/pivot.rs`, `crates/app/src/dialogs/pivot.rs`), choices **unmeasured**:

- Worksheet > Pivot Table... opens the window with the selected columns (or the sheet's first
  columns) as row source, column source and data, then `wpivot`'s defaults. OK writes a new sheet
  `Pivot1`, `Pivot2`, ... of the same workbook, shows it, and is one undo step ("Pivot table").
- Keys: a cell's number or text; numbers sort before texts, numbers by value, texts by characters
  (`0` and `-0` are one key). Several row sources give one row per combination, one label column
  each, compared column by column.
- Source rows: rows hidden by the filter are left out, and so are rows with an empty or masked cell
  in any row source or the column source. A masked, text or empty data cell is missing: Count still
  counts the row; the other methods skip it. A combination with no value is missing (0 with "Show
  Missing as 0", else empty).
- Totals sum the cells shown (after normalizing). Sorting by totals uses the totals before
  normalizing; equal totals keep the labels' ascending order; "None" keeps the order of first
  appearance. Normalize divides each column by its total (a zero total gives empty cells).
- Output columns: the label columns (Long Name the source column's name; the first is X), then one
  Y column per column key with its label in the chosen position (Long Name, Comments, or after the
  data column's Long Name, or the method's name for Count), then Row Total (its name in the same
  position). The Column Total row has "Column Total" in the first label column; its Row Total cell
  is the grand total.
- **Combine, extra values and the parameter row**: below (T811).

**Measured in Origin 2016 (T276, 2026-11-21)**, `wpivot` on Region (A: East, West, East, North, West,
East, North, East), Product (B: pen, pen, ink, pen, ink, pad, ink, pen) and Sales (C: 5, 3, 2, 7, 4, 1, 6,
8), read cell by cell (`re-workspace/scratch/pivot-measure/`); Argos now matches every item:

- The sheet is `Pivot1`, `Pivot2`, ... of the input book; counts, sums, means, maxima and missing
  combinations (0, or `--` with `zero:=0`) as above.
- **Names.** The value columns' method label is `Count`, or `Sum of C`, `Mean of C`, `Max of C`,
  `Min of C` (the data column's name). pos 1 (default): label column Long Name = the row source's name;
  value columns Long Name = the method label, Comments = the key. pos 0: the label column's name moves to
  Comments (Long Name empty); value columns Long Name = the key, Comments = the method label. pos 2:
  label column as pos 0; value columns Long Name = the data column's own Long Name + `_` + the key
  (`_ink` when it has none), Comments = the method label.
- **Totals.** The row-total column is named `Total_<row source>` (`Total_A`) in the key's place, with
  the method label in the other; the column-total row's label is `Total_<column source>` (`Total_B`).
  Every total applies the method to all records of its row, column or the table: a Mean table's North
  total is the mean of North's records (6.5), not the sum of its cells, and the grand total is the mean
  of all values (4.5); for Count and Sum this is the same as adding the cells.
- **Sorting by totals** uses those totals: a Max table puts East (8) above North (7).
- **Normalize** (percent, with totals): each column, the row-total column included, is divided by its
  own total (East's total 16 of 36 is 44.44 %), and the column-total row is 100.

**Combine Smaller Values, extra values, user parameter position (T811, not measured)**, from
OriginLab's wpivot reference, Pivot Table page and Pivot Table tutorial (dialog texts and result
pictures; docs.originlab.com/x-function/ref/wpivot, origin-help/wks-pivot-table,
tutorials/pivot-table):

- *Combine Direction* None (default), Column or Row, one side only. *Mode*: By Percent of Grand Total
  (a category whose total is less than the percent of the grand total is small), By Percent of
  Reference Row/Col (its value in the reference row or column against that row's or column's total),
  Top N of Grand Total or of Reference Row/Col (not among the N largest is small). Totals and values
  apply the summarize method to the records (as T276 measured for totals), so a Mean table compares
  means. The small categories are combined into one, computed from their records by the same method,
  placed last whatever the sort, and labelled *Others* by default. With none small there is no such
  column (the tutorial's one-category picture).
- With the combine side as rows the label goes in the first row-label column; the others are missing.
- *Row/Column Source Extra Values* (`A|B|C`, the dialog's text; several row sources joined by `_`):
  categories the table has even without records. They take part in label and total sorts, one without
  a total last. An extra value is never combined, and the Others column stays (empty) when only extra
  values were small, as one tutorial picture shows. A combination of a category without any records is
  0 (Count, Sum; missing with zeros off) or missing (Mean, Min, Max), as the Pivot Table page says.
- *User Defined Parameters* (`pos` 3): value columns keep the method label as Long Name, have no
  Comments, and hold the key in a user parameter row. *From Column* (`udlabel`) names the row: the
  column source's Long Name (default), Short Name, Comments or Units, or a typed name.
- A total exactly at the percent: the pages disagree. The wpivot reference merges totals "less than"
  the percent, so an equal one stays; the Pivot Table page and the tutorial list those "exceeding" it,
  which would merge an equal one. Argos follows the reference (rounding within 1e-12 of the percent
  counts as equal).
- Argos's own choices where the pages say nothing: ties at the Top N edge go by label, ascending; a
  category without a value (Mean of nothing) is small in the percent modes and ranks last in Top N;
  percent modes refuse when the total is zero or missing, or is a sum or mean whose values cancel to
  rounding noise (measured against those values only); N must be a whole number of at least 1; a
  reference that is not a category is refused. A label is matched as given, then without the blanks
  around it.
- The command line reads the whole sheet and refuses `--rows`, `--x-range` and `--y`. It also refuses
  an option it would not use (MCP too): `--mode`, `--threshold`, `--reference` or `--label` without
  `--combine column|row`, `--reference` with a mode that has none, `--param-from` without `--info param`.
- CLI: `argos analyze pivot FILE --row A,B --column C --data D --method sum --combine column --mode
  percent|ref-percent|top|ref-top --threshold 30 --reference R --label Others --extra-rows "a|b"
  --extra-columns "c|d" --info param --param-from L` (and `--row-totals`, `--column-totals`,
  `--sort-rows`, `--sort-columns`, `--normalize`, `--no-zeros`); MCP: `analyze` with `tool: "pivot"`.

## 13o. User workbook templates: Save Template As on a workbook (T160, 2026-11-19, not measured)

Origin saves a workbook as a template (`.otw`/`.otwu`) from File > Save Template As..., and File > New >
From Template lists workbook templates by file name (T103 measured the submenu: `Assays.ogw` and the like).
Nothing about what an Origin workbook template keeps was measured (Origin COM was unavailable); Argos's
choices below are **unmeasured**, and Origin's own template files are never read or written.

- **Saving** (File > Save Template As... on a workbook; greyed without a template folder): the same name
  prompt as a graph template (graphing 24), filled with the book's short name; OK writes
  `<name>.argosbooktemplate` in the same templates folder. Graph and workbook templates have names of
  their own: a workbook template never replaces a graph template of the same name, and the reverse. The
  file is a `.argos` archive with the marker `"template": "workbook"` holding one workbook without values.
- **What is kept** (`argos_core::BookTemplate::from_workbook`): the book's long name and every sheet (name,
  long name, comments, tab label, view switches, frozen panes, category fonts, row filter, conditional
  formats, cell formats), and per column the short and long names, units, comments, user parameter rows,
  designation, number format, storage kind (numeric, text, text & numeric), width, hidden and categorical
  flags, sampling interval and the Set Column Values formula with its recalc mode and rows. **Dropped**:
  every value, masks, cell notes, Set As Begin/End ranges, analysis marks and fit-result flags, the import
  source and the comparison source of a report sheet.
- **New from a template** (File > New > From Template, after the graph templates and a separator; More...
  picks either kind of file): a new workbook built like the template with fresh ids and a free `Book<n>`
  name, shown in front, one undo step ("New workbook from template"). Formula columns stay empty until
  their inputs change.
- **Managing**: Plot > User Templates > Manage... lists the workbook templates under their own heading,
  with Rename (refused onto another workbook template's name) and Delete.
- **Analysis templates** (File > Save Workbook As Analysis Template... on a workbook, T163, 2026-11-19,
  **unmeasured**: OriginLab's Analysis Template help pages returned 404 on 2026-11-19 and Origin COM was
  unavailable): the same prompt, titled "Save As Analysis Template", writes a workbook template as above
  that also keeps the book's recalculating analysis runs (Recalculate Auto or Manual, `AnalysisLink`)
  whose input, result and target columns are all in the book (`BookTemplate::analysis_from_workbook`);
  runs that read or write another book are left out. Values are cleared as for a workbook template; the
  result columns keep their Auto/Manual mark. It is listed with the workbook templates. A new book from
  it gets the runs with its own column ids: data put into an input column runs an Auto run at once (in
  the same undo step, results written into the template's result columns) and marks a Manual run
  pending. Origin's `.ogw`/`.ogwu` files are never read or written.
- Not done: Origin's analysis-template options (unknown), CLI and MCP access, Origin `.otw` files.
- Tests: `crates/core/src/book_template.rs`, `crates/io/src/user_templates/tests.rs`,
  `crates/app/src/app/ui_tests/user_templates.rs`.

## 13p. File > Batch Processing... (T165, 2026-11-19, not measured)

Origin's Batch Processing (`batchProcess`) runs an analysis template on many data files. Its dialog and
options were not measured (Origin COM unavailable, OriginLab's help pages for it not read); Argos's
window is its own, **unmeasured**:

- File > Batch Processing... (workbook and graph windows; greyed without a template folder) opens
  "Batch Processing": a Template list (the saved workbook templates, T160/T163), the Data files list with
  Add Files... (system picker, several at once; a file already listed is not added twice), Remove and
  Clear, OK (enabled with a template and at least one file) and Cancel.
- OK reads each file with the automatic importer and its default options (as File > Import) and makes
  one workbook per readable file from the template (`Project::new_workbook_from_template_with_data`):
  a free `Book<n>` name, the long name the file's name, the file's first sheet filling, in order, the
  data columns of the book's first sheet (columns that are neither an analysis run's results nor
  formula columns), each taking the file's values and the long name, units and comments the file gives
  while the template's designation and format stay; file columns beyond them are left out. Then
  what is calculated follows the new data, each after what it reads: the Auto formula columns, the cell formulas and
  the book's analysis runs (Auto and Manual alike; the tools that can be linked, so not Statistics on Columns). A
  Manual formula column stays pending, and an analysis of it is a problem of that book.
- All books are one undo step ("Batch processing"); the last book comes to the front. Files that cannot
  be read are skipped and named in the status line with any analysis problem; when no file can be read,
  the window stays open with the error.
- Summary (T233, **unmeasured**): Summary Sheet lists "(none)" and the sheets of the chosen template
  (it goes back to none when another template does not have the sheet); Dataset Identifier (default
  "Dataset"; empty is "Dataset") and Delete Intermediate Books are enabled with a sheet. With a sheet,
  after the books are made and calculated (cell formulas and analyses too) a new workbook, long name "Batch
  Summary", one sheet "Summary", holds for each book in file order every row of its sheet of that
  name (as many rows as its longest column), each row led by the file name in a first text column
  (designation X) named by the identifier. The other columns follow the template sheet: long name
  (the short name when it has none), units, comments and designation; values only (no formulas), text
  cells kept. With Delete Intermediate Books the books made are deleted with their analysis runs once
  the summary is made. All of it is the one undo step; the summary comes to the front and the status
  line names it.
- Without a window (T235): `argos batch FILES... -t TEMPLATE.argosbooktemplate [-o project]
  [--append] [--summary SHEET [--identifier NAME] [--delete-books] [--summary-csv FILE]]
  [--report NOTES --report-folder DIR [--report-book BOOK] [--report-format html|md]]` does the same
  run (`Project::batch_process`, shared with the window), reading the files with the usual read
  options; an unreadable file is skipped with a warning, a summary sheet the template lacks is an
  error before anything is written. `-t` takes a template file path, or a name: a file of that name in
  the current folder is used first, else the saved workbook template of that name in `--templates-dir`
  (else `$ARGOS_TEMPLATES_DIR`, else the settings folder), as `argos plot -t` looks up graph templates.
  An unknown name is refused with the saved names listed (not measured: Argos's choice).
  Calculated columns, cell formulas and linked analyses follow the new data before the summary is collected and before
  anything is written: the window, the command line and MCP share this (`Project::batch_process`).
- `--report` (T583) is Report for Each File: the Notes window named NOTES (name or long name) of the project at
  `--output` is re-pointed at each book made, as the window does, and written to DIR as `<file name>.html` or
  `.md` (`--report-format`, html by default); `--report-book` defaults to the first book the links name. It needs
  `--append` (the window must be in the project, so an unknown name is refused before anything is written) and
  is refused with `--delete-books`. The report is written after the books are made and before the project is saved
  (a failed save then leaves reports of books the project lacks, not measured: Argos's choice); a `--report-book`
  that no link of the report names (letter case ignored) is refused before anything is written, naming the book the
  links do name; the window is not changed (not measured: Argos's choice). Reports whose names differ only in letter
  case are one file, as on Windows and macOS. Two files of one name would write one report name: the
  second is not written and a warning names it (an existing report of an earlier run is replaced, as the window does).
- Not done: import filters saved in the template, the graph-window variant that runs a graph template,
  Origin's own summary layout and identifier choices, Minimize/Hide for intermediate books. MCP:
  `batch_process` (T238, mcp.md), with the read options of `import_files`; a template by name stays
  command line only.
- Tests: `crates/core/src/book_template.rs`, `crates/app/src/app/ui_tests/user_templates.rs`.

## 13q. Add Column to All Sheets (T359, 2026-11-22, not measured)

Origin 2026b can add or insert a matching column with its formula in several related sheets of a workbook, folder
or project; Origin 2016 cannot, so this is Argos's own. Column > Add Column to All Sheets... asks for a Long Name,
Units, an optional Set Column Values formula with its Recalculate mode (None, Auto, Manual) and the sheets: every
sheet of this workbook (default) or every sheet of every workbook. OK adds one Y column at the end of each of those
sheets (`Project::add_column_across_sheets`, `argos_core::across`); the formula runs in each sheet against that
sheet's own columns (`col(B)*2` reads each sheet's B). A formula that fails in any sheet adds nothing and the window
names the sheet. One undo step ("Add column to all sheets").

T412: the sheets can also be "every sheet of every workbook in this folder": the workbooks of the project folder
holding this workbook (the first subfolder that lists it, else the root, which holds every workbook) and of its
subfolders (`AcrossScope::Folder`, `Project::folder_of`). After Column (a short name, letter case ignored, else a long
name) puts the new column right after that column in each sheet that has one; other sheets get it at the end.

T418: "Only the ticked sheets" lists every sheet of every workbook ("Book1 / Sheet1"), starting with this workbook's
sheets ticked; OK adds the column to the ticked ones only (`AcrossScope::Sheets`), in book and sheet order. With none
ticked the window says there are no sheets to add the column to.

## 13r. Column > Flash Fill (T430, 2026-11-24; Origin 2026's Flash Fill and Smart Formula, Argos's own, not measured)

Origin 2026 infers a text rule from an example, previews it, and fills static values or keeps a calculation. Origin
2016 has no Flash Fill.

- **Examples and sources:** the column's non-empty cells are the examples; the sources are the columns to its left
  that hold any text or number (when two or more, the window has a tick for each: untick the sources the rule
  may not read, and it searches again on the ticked ones only; with none ticked it says there is no rule and
  Fill Values and Keep Formula are off; not saved with the project), read as text: a number as its digits, a date or time as the sheet shows it in its
  column's format (T493; before, a date was read as its day number).
- **Rules:** a rule joins pieces: fixed text, a whole source cell, a word of one (a run of letters and digits,
  counted from the start or the end) or its first or last one to four characters (T468: `Jo` of `John`, `17` of
  `2017`, written `left(token(...), n)` and `right(token(...), n)`), each as is, upper case or lower case. One rule
  must build every example. The search tries longer pieces first, then prefers a cell to a word, a word to an
  initial and an initial to fixed text, and a word counted from the nearer end (from the start when equal). So
  `John Smith` -> `Smith, J.` gives `token(col(A)$, -1) + ", " + left(token(col(A)$, 1), 1) + "."` and
  `Mary Ann Lee` gives `Lee, M.`; a second example settles a choice (`a b` -> `b` with `c d e` -> `d` is word 2).
  The search gives up after 2000 steps; then, as when nothing fits, the message asks for another example.
- **Arithmetic** (T521): when every example is a number, an arithmetic rule of the sources whose cells (in the example
  rows) are all numbers may build them instead: for each pair of such sources in column order their sum, difference
  (either way), product, ratio (either way) and mean, the first that fits; then, with two examples or more,
  `a * x + b` of each source through the first two examples with different x (a and b written to 12 significant
  digits; not a constant and not a copy). A result fits when it equals the example (to 1e-9 relative), or, when some
  example is typed with decimals, once rounded half away from zero to the most decimals typed (`1` and `3` typed as
  `0.33` is `round(col(A) / col(B), 2)`); whole-number examples are never rounded (`5` and `2` typed as `2` is not the
  ratio). A text rule made of source pieces alone (no fixed text) still wins (`7` from a cell holding 7 is a copy,
  `col(A)$`); a text rule that needs fixed text gives way to an arithmetic rule that fits (`2` and `3` typed as `5` is
  `col(A) + col(B)`, not the fixed text `5`). One example of one source (`2` -> `4`) gives no arithmetic rule. The
  formula is a number formula (`col(A) + col(B)`, `(col(A) + col(B)) / 2`, `1.8 * col(A) + 32`, `col(A) - 1.5`), the
  values are written without binary noise (12 significant digits: `98.6`, not `98.60000000000001`), and a row whose
  source is not a number stays empty.
- **Dates in arithmetic** (T594): the arithmetic reads a date or time cell (of a source or of the examples) by its
  stored value in days, not as shown, so the days between two date columns are their difference (`10` and `28` typed
  for 2026-01-01/2026-01-11 and 2026-02-01/2026-03-01 is `col(B) - col(A)`), and a date column whose examples are a
  date column plus a fixed number of days is `col(A) + 7` (two examples fix it; one does not). A date column's
  results are shown and written as dates; a time of day is a fraction of a day.
- **As you type** (T602): after a cell edit, when the column's typed cells are two or more examples that are not all
  numbers, and a text rule (not arithmetic) builds them all from the columns to the left and would fill at least one
  empty row, a small window **Flash Fill Suggestion** (bottom right) asks "Fill N more row(s) of column B by the
  pattern of your examples?", with the formula and the first three values. **Fill Suggested Rows** writes them as
  Fill Values does, in one undo step ("Flash Fill"); **No Thanks** or Escape closes it, and the next cell edit
  replaces it. One example, number examples and arithmetic rules raise nothing (use Column > Flash Fill...).
- **Read from (T430):** with two or more source columns (the non-empty columns to the left of the target, as
  `Project::flash_fill_sources` gives them), a tick for each one says which columns the rule may read; all are ticked
  at first. A change searches again on the ticked columns (`Project::flash_fill_from`), and the rule, the preview and
  the formula that Keep Formula writes name only those. With no column ticked the window says there is no rule and
  Fill Values and Keep Formula are off until one is ticked again. The ticks are not saved; nothing is written until
  Fill Values or Keep Formula. The list scrolls when there are very many columns. Argos's choice, not measured.
- **The window "Flash Fill":** the rule as a formula ("cannot be written as a formula" when its fixed text holds a
  `"`), and a preview of the first 8 rows (sources | result, the examples marked). Fill Values writes the results,
  the examples as typed; a row with no source text stays empty. A number or date column stays one when every other
  result reads as a number (a date or time in a date column) as if typed into it (T493: `2017` from `run 2017 a`
  stays a number, `1999-12-31` stays a date); a Text & Numeric column takes each result as typed; otherwise the
  column becomes text. Keep Formula sets the formula as the
  column's formula, recalculated automatically (Set Column Values' Auto). Either is one undo step ("Flash Fill");
  Cancel and Esc change nothing.
- **Not done:** arithmetic on dates, of three or more columns, or mixed with text pieces; substrings that are not the
  first or last characters of words, conditional rules, suggestions while typing, and a
  number result in Keep Formula for a text rule (the formula gives text).

## 13s. View > Project Browser (T433, 2026-11-24; Origin 2025b's Project Browser, Argos's own, not measured)

Origin 2025b added a Project Browser that searches a project-wide list of sheets, columns, graphs and folders,
previews matches and edits the metadata of several at once. Origin 2016 has none.

- **The list:** every workbook, then its sheets, each followed by its columns, in project order, then every graph.
  Columns: a tick, Kind, Name (short name), Where (`[Book1]` for a sheet, `[Book1]Sheet1` for a column), Long
  Name, Units, Comments (first line). At most 500 rows are drawn; the count above the list says how many match.
- **Search and Show:** the search (ignoring case, as you type) keeps the rows where any of Name, Where, Long Name,
  Units or Comments holds it (and Folder, T486); Show keeps one kind (All, Book, Sheet, Column, Graph, Matrix, Matrix Sheet). Tick All Shown ticks the rows
  the list shows; Clear Ticks unticks every row.
- **Preview and Go To:** clicking a name makes it the previewed item: a column's row count and first 5 values, a
  sheet's columns and rows, a book's sheets, a graph's layers and plots. Go To, or a double click on a name, opens
  the item as a Find in Project hit does (its folder, window, sheet and column); the browser stays open.
- **Set:** Set [Long Name | Units | Comments] to [text], Apply to n Ticked: n counts the ticked items that have the
  field (columns have all three, sheets a Long Name and Comments, books and graphs a Long Name). One undo step,
  "Set Units" etc.
- **Sorting (T466):** a click on a column header sorts the list by that column, ignoring case and keeping project
  order among equal entries (a triangle marks it); a second click reverses it.
- **Editing in place (T466):** a double click on a Long Name, Units or Comments cell of an item that has the field
  opens a text box with the whole text; Enter writes it (one undo step, "Set Units" etc.), leaving the box otherwise
  changes nothing.
- **Folders and matrices (T486, 2026-11-26):** a Folder column after Where gives the project folder of the item's
  window (`Raw/Day 2`; empty in the root folder), searched like the others and sortable. Every matrix book follows the
  graphs, each followed by its sheets (`[MBook1]` in Where); Show has Matrix and Matrix Sheet. A matrix book has a Long
  Name; a matrix sheet's Long Name, Units and Comments are those of its values (the Z labels), so they are set and
  edited like a column's. The preview says a matrix book's sheets and a sheet's rows x columns; Go To opens the book.
- **Picture of a graph (T433, Argos's choice, not measured):** a graph's preview also draws the graph small, below
  its text: fitted in a box of 320 by 200 points, keeping the page's proportion, drawn by the Notes
  Preview's renderer (`figure_texture`, `crates/app/src/dialogs/project_browser.rs`). It is drawn again only when the
  graph or its data changes (the revision and what the graph was drawn from), and only one picture is kept. Another
  item, a graph that is gone and another project leave none; books and other items keep the text alone.
- **Not done:** other metadata (user parameters, sheet tab colours).

## 13t. File > Import > Auto Refresh (T442, 2026-11-25; Origin 2019b Data Connectors / 2026 periodic refresh, Argos's own, not measured)

Origin keeps a linked source in a workbook and reloads it on a configurable, pausable timer. Origin 2016 has only
Re-Import (13l, T98). Argos adds a timer to Re-Import Directly.

- **The window "Auto Refresh"** (File > Import, on an imported workbook, below Re-Import...): the source file; Check
  every [N] seconds (5 to 86400; 60 for a book without a refresh); Only when the file has changed (on); Paused (off);
  OK, Stop Refreshing (when the book refreshes), Cancel. OK and Stop Refreshing are one undo step ("Auto Refresh").
  A book that was not imported is refused (the command is greyed, as Re-Import is).
- **The timer:** each refreshing, unpaused book is checked N seconds after the setting is made or the window opens,
  then every N seconds. With "only when changed" the file is read again only when its modification time differs
  from the last read; otherwise every time. A read is Re-Import Directly (values replaced, labels kept, graphs
  follow) and one "Re-import" undo step; the status line says what was read.
- **Failure:** a file that cannot be read pauses the book's refresh (an "Auto Refresh" step) with a message, so a
  missing file is not tried again until the user unpauses it.
- **Saved:** the setting is in the workbook (`Workbook::refresh`) in the `.argos` file; the timer runs while the
  project is open.
- **The mark (Argos's choice, not measured):** a workbook with Auto Refresh has a small disc at the upper right of its
  Project Explorer icon: green while it runs, amber with two white bars when paused. The row's tooltip says
  "Auto Refresh: every 60 s" or "... every 60 s, paused". The mark goes when Auto Refresh is stopped.


Keep the data out of the project file (T534, Origin's Data Connector option, not measured): the Auto Refresh window
has "Keep the data out of the project file" (`Workbook::skip_saving_data`, saved with the book). The project file
then holds the book's columns, labels and link but empty data members; opening the project reads the source again
with the saved importer settings (`argos_io::read_skipped_books`), keeping column ids so plots
and formulas keep their data. Opening is no Re-Import (T821, Argos's choice): cell links, cell formulas, column formulas and
masks of the book stay, and what they calculate, in the book and in cells that follow it, is worked out from the values
just read. Analyses keep their saved results. Values that the user typed into such a book are not in the file and are
lost, as before. A source that cannot be read leaves the book empty with a note in the opening
messages. The option works with or without the timer; Stop Refreshing keeps it.

## 13t2. File > Import > Data Connector (T625, 2026-12-02; Origin 2019b Data Connectors, Argos's own window, not measured)

Origin 2019b shows a workbook's link to its source as a data connector with a chosen subset of the data. Argos's
imported books already keep their source file and reader settings (13l, T98; PDF pages, T601); this window shows that
link and its subset and gathers the commands that act on it.

- **The window "Data Connector"** (File > Import, on an imported workbook, below Auto Refresh...; greyed otherwise):
  Workbook, Source (the file), Importer, **Data subset** in words, Auto Refresh ("Off", "Every N s", "Every N s,
  paused") and Project file (whether the data is kept out of it, T534). The data subset: a text file's rows and
  columns ("Rows 2 to 50, 1 read then 1 skipped", "Columns 2 to the end"); an Excel workbook's sheets ("Sheets
  Results, sheet 3", "Every sheet, hidden ones too", "Every visible sheet") and rows and columns; a PDF's pages
  ("Pages 2-4", "Every page"); "The whole file" when nothing narrows it; settings that cannot be read say so.
- **Change Subset...** reopens the reader settings on the same file: the import window of Re-Import... for text and
  CH Instruments books (T98), the Excel import window started from the book's saved settings with its saved sheets
  ticked (T626), the PDF Tables window with the book's pages for a PDF (T601); OK replaces the book's data in one
  "Re-import" step and keeps the new settings. Greyed for other importers.
- **Refresh Now** is Re-Import Directly; **Auto Refresh...** opens 13t.
- **Disconnect** keeps the data and forgets the file: the book's source and Auto Refresh are removed and its data is
  saved with the project again, one undo step ("Disconnect Data Connector"); Re-Import, Auto Refresh and Data
  Connector are then greyed for the book.
- Every command closes the window.

## 13u. Cell formulas and the Formula Bar (T448, 2026-11-25; Origin 2019 / 2021, Argos's own rules, not measured)

Origin 2019 calculates individual cells alongside column formulas and Origin 2021 edits their expressions in a
Formula Bar. Origin 2016 has neither.

- **Entering:** a cell typed (or set from the Formula Bar) as `=` and an expression keeps a cell formula; the
  expression is checked first, and one that cannot be read is refused with a message (the cell keeps what it had).
  It is one undo step, "Cell Formula". A cell link on the cell ends (T211).
- **The expression:** a column formula (expression-language.md) in which a spreadsheet reference names a cell:
  `B3` is column B (short name, capital letters) row 3, `A1:A5` rows 1 to 5 of A, `Sheet2!B3` a cell of another
  sheet of the workbook. A reference needs the sheet to have that column, is not inside quotes and is not followed by
  `(` (so `LOG10(x)` stays a call). `sum(...)` is the total of its range, as in a spreadsheet (`total`; in column
  formulas `sum` is Origin's running sum). The value is the first row's result of the formula read in the cell's
  sheet; a text result goes into the cell as a linked text does (13j0, Texts). So a number that a formula writes as
  text with fixed decimals (`text(B1*1,".2")$`) shows as its column shows numbers (`2.50` as `2.5` in General); to see
  fixed decimals, set the column's format or use a Text column.
- **Recalculation:** inside every edit's undo step, with the cell links, calculated columns and mirrors, every cell
  formula of the project is worked out again; formulas that read formula cells settle however many there are in a row,
  and one that reads itself, also through others, leaves its cell as it is (T821, 13j0). `now()` and `rnd()` have one
  value in an edit, and each cell has random numbers of its own, so `=rnd()` in two cells or filled down gives different
  ones (Argos's choice). A formula without a result leaves its cell
  without a value: a missing number, copied as `--` and shown as `--` where the sheet shows missing values ("Missing
  display (T59)"), also in a cell that was empty before, for example a pasted one (T825).
- **Writing over (T821, Argos's choice, not measured):** whatever writes into a formula cell ends its formula and stays,
  also where it is the value the cell shows already: typing, Paste, Paste Link, Cut, Clear, Fill, Fill with row or random
  numbers and patterns, Flash Fill, Replace, Set Column Values, Clear Worksheet, Copy Columns to (with Copy Data off it
  empties the column, as Origin does), Re-Import, moving or
  deleting a data point on a graph. Moving rows, a new type and a new format are no writing. Re-Import ends
  the formulas of the cells that the file fills (13l). Commands say what they wrote (`Worksheet::cells_written`), and after each edit
  the document compares every formula cell with the value its formula had put there, so a command that says nothing
  cannot leave a formula that writes over the user's value.
- **`$` and Fill Down (T455):** `$A$1`, `A$1` and `$A1` name the same cell as `A1` (a `$` after `)`, before
  anything but a capital letter or digit, or in quotes is not a marker, so `col(A)$` and `$(...)` keep their
  meaning). The Formula Bar has Fill Down when the current cell has a formula: the formula goes to every cell below
  it down to the sheet's last row with data, each copy's row numbers moved by its distance except those with `$`
  before the row (`A1*$A$1` in row 1 becomes `A3*$A$1` in row 3); a reference to a column the sheet does not have
  is left as typed. One undo step, "Fill Down".
- **The Formula Bar:** View > Formula Bar (on a workbook) shows or hides it for every workbook; it is off to start
  with (Argos's choice, so the grid keeps its place). It is a strip above each workbook's grid (below its sticky
  notes): the current cell's name (`B1`, when exactly one cell is selected), `fx`, and a text box with `=` and the
  cell's formula, or the cell as shown. Enter writes the text as if typed into the cell; leaving the box otherwise,
  or Esc, changes nothing.
- **Saved:** the formulas are on the sheet (`Worksheet::cell_formulas`) in the `.argos` file.
- **Moving rows (T462):** inserting, deleting, sorting, reversing and filtering rows move a formula cell with its row (as
  cell notes move); a deleted row's formula goes with it.
- **Pasted formulas (T492, as a spreadsheet takes pasted text):** a pasted cell whose text starts with `=` becomes a
  cell formula when it can be read, with the spreadsheet names that differ replaced (`AVERAGE(` is `mean(`, `PI()` is
  `pi`; T499: STDEV and STDEV.S `sd`, STDEVP and STDEV.P `stddevp`, VAR.S `var`, POWER `pow`, TRUNC `int`; T785: MOD
  `rmod2`, a remainder of real numbers with the divisor's sign, as in the Excel import; and the
  comparisons `=` and `<>` written `==` and `!=`; T464/T499: AND, OR and NOT written `&&`, `||` and `!` (`AND(a, b)`
  is `((a)&&(b))`; a range or a bare cell reference among the arguments of AND or OR is refused), COUNT of a range
  `count(range,1)` (the numbers of the range, a one-row range too); a COUNT of a single cell is refused, and
  Argos's own `count(A1:A3, 2)` in small letters and `count(col(A))` stay as they are; IF, SUM, MIN,
  MAX, MEDIAN, VAR, SQRT ... are the same, any case; INT keeps the meaning of Origin's function, truncation); one that
  cannot be read is pasted as its text, as if typed. A formula with any call that cannot be read (a COUNT of one cell,
  say) is not a cell formula as a whole: Argos would otherwise count the other calls' cells by its own rule, so no part
  of it is rewritten and the text is kept. Commas inside the parentheses of a field that starts with `=` do not split the pasted text (T499), so
  `=IF(A1>1, 2, 3)` pastes as one cell.
  The column's type is decided by the other pasted cells. Every pasted cell loses the formula it had, as a cell typed
  over does; all formulas are worked out once after the paste, so a pasted formula reads cells pasted with it. The
  status line counts the cell formulas. Pasting a text that is not a copy's own takes the text as it is.
- **Copied formulas (T492, Argos's own rules, not measured):** Copy (values, with or without full precision; not
  label rows, not another part, not Cut) keeps the formulas of the copied cells inside Argos beside the copied text
  (`CopiedFormulas`, as they were at the copy). Other programs get the same text as before; only Argos's own paste
  of that exact text (CRLF read as LF) uses the formulas. Each formula is pasted moved as Fill Block moves one: its
  relative rows by the target row minus the source row, its relative columns by the target column position minus the
  source column position (the copied columns need not be neighbours), `$` kept. A transposed paste lands the block's
  line r and field c at row + c and column + r. A relative row moved above row 1 gives `#REF!` (the formula names no
  cell, so its cell is empty, as 13u's `#REF!` rule says); a column moved off the sheet is `#REF!` as before. A
  reference to a column that the copied sheet has but the paste's sheet lacks moves by its rows and keeps its column
  as written. A reference to another sheet (`Sheet2!E1`, also a range) moves by its rows whatever columns this sheet
  has, in Fill Down and Fill Block too. A locked (calculated) column takes no formula. A formula that names a sheet (`Sheet2!A1`) pasted into
  another workbook is pasted as its value, since that name would mean the other workbook's sheet; `!=` and the unary
  `!` name no sheet, and `[Book]Sheet1!A1` names its book, so those keep their formulas; references without a sheet
  mean the target sheet. The paste is one step, 'Paste'; the formulas are worked out once after it, and the status
  line counts them. A Cut paste, a copy of label rows and text from another program paste values only.
- **References follow rows (T491, as a spreadsheet does):** inserting or deleting rows of some columns (whole rows or
  cells shifted) rewrites every formula of the sheet whose references name those columns of this sheet (plain `B3`
  or `ThisSheet!B3`): a reference at or below the insertion moves down by the rows inserted, one below deleted rows
  moves up; a range (`A2:A5`) grows when rows are inserted after its first row and up to its last, and shrinks by its
  deleted rows; a reference to a deleted cell, or a range all of whose rows were deleted, becomes `#REF!`, so the
  formula no longer runs and its cell is empty. `$` keeps its place in the text but does not hold the reference (it
  only matters in Fill Down). Sorting rewrites no reference.
- **Across sheets and column edits (T629):** the book's other sheets' references that name this sheet
  (`Sheet1!B3`, ranges too) follow its inserted and deleted rows the same way. A reference names its column by short
  name, so moving a column (Move Columns, Swap) changes nothing; changing a column's short name (Column Properties)
  or a sheet's name rewrites every reference of the book to the new name, and deleting a column turns its references
  into `#REF!` (the formula cells are then empty). A new name a reference cannot spell (a column name that is not
  capital letters, a sheet name with other than letters, digits and `_`) also gives `#REF!`.
- **Fill Right (T630):** the Formula Bar's Fill Right copies the current cell's formula to the same row of every
  column on its right in the sheet; in the copy `k` columns along, each reference's column moves `k` places in its
  sheet's column order (the sheet it names, else this one), except where `$` stands before the letters; rows stay. A
  reference moved past the last column, or onto a column whose short name a reference cannot spell, becomes `#REF!`.
- **Formula marker (T631):** a cell that holds a cell formula has a small blue triangle in its upper-left corner (a
  note keeps its red tab in the upper right) and shows `=formula` when the pointer rests on it, unless the cell has
  a note, whose popup wins. Argos's own look.
- **Other workbooks (T632):** `[Book2]Sheet1!B3` and `[Book2]Sheet1!A1:A5` read a sheet of another workbook, named
  by its short name in any case; they become the column formula's `[Book2]Sheet1!col(B)[3]`. A book, sheet or column
  that does not exist leaves the reference as typed (the formula cannot run, its cell stays empty). Fill Right leaves
  them as written. They follow the other book's inserted and deleted rows, its column and sheet renames, its deleted
  columns (`#REF!`) and the book's own rename (T637), as references inside a book follow its edits.
- **Fill Block (T633):** with a block of cells selected whose top-left cell holds a formula, the Formula Bar shows Fill
  Block: the formula goes to every other cell of the block, each copy's relative rows moved as Fill Down and its
  relative columns as Fill Right by its distance from the top-left cell. One undo step, "Fill Block".
- **Not done:** cell formulas in `.opj` files.

## 13v. Worksheet > Data Sets (T533, 2026-11-30; Origin 2026b Pro's Life Science structured tables, slice 1, Argos's own, not measured)

Origin 2026b gives experimental data explicit group, replicate, time or survival roles and offers table-specific
graphs and analyses. Origin 2016 has none. Argos's first slice covers data sets with replicates.

- **Roles:** a data set is the columns of a sheet whose user parameter `Group` holds its name; a column's `Role` is
  `Replicate 1`, `Replicate 2`, ... (or `Value` for a data set of one column) for its replicates, or `Mean`, `SD`,
  `SEM`, `N` for summaries. Prism files import with these parameters (import-prism.md, T447).
- **Group Selected Columns... (Worksheet > Data Sets):** the selected columns become one data set, their replicates
  numbered in selection order; the window asks for the name (the first column's long name, else "Data set 1", to
  start with). A column without a long name takes the data set's name. One undo step, "Group Data Set".
- **Summarize Replicates:** a new sheet `Summary` (`Summary2` ... when taken) after the others, shown: the sheet's X
  column (copied with its long name and units), then for each data set with replicate columns, in sheet order, its
  Mean (Y), SD (Y error, n - 1), SEM (SD / sqrt(N), Disregard, T588) and N (Disregard) per row, each with the data set as long name, the statistic as
  comment and `Group`/`Role` parameters. Missing and masked cells are left out of a row; one value gives a missing SD,
  none a missing mean and SD and N 0. One undo step, "Summarize Replicates".
- **Summarize and Plot Mean +/- SD:** the same, then a Line + Symbol graph of the means, each with its SD column as
  error bars, in the same undo step.
- **Compare Data Sets (One-Way ANOVA) (T588):** a new sheet `Data Set Values` (`Data Set Values2` ... when taken)
  with one column per data set holding all its replicate values, row by row (missing and masked cells left out; long
  name and `Group` = the data set, `Role` = `Values`), then the one-way ANOVA report of those columns (Tukey means
  comparison, alpha 0.05, as Statistics > ANOVA's defaults) on a sheet of its own, shown. Two or more data sets are
  needed. One undo step, "Compare Data Sets".
- **Survival data sets (T589):** `Role` `Survival` marks a survival data set, as GraphPad Prism's survival tables:
  each cell is 1 for an event (death) or 0 for a censored case at the time in the sheet's X column, and an empty cell
  is a subject not in that set. Group Selected Columns... has a "Survival data (1 = event, 0 = censored)" box, and
  `.pzfx` survival tables import with this role. Survival data sets are not replicates (Summarize and Compare leave
  them out).
- **Kaplan-Meier of Survival Data Sets (T589):** a new sheet `Survival Data` (`Survival Data2` ...) with one row per
  subject: its time (the X column's long name, else "Time"), Censored (1 = censored, 0 = event, the Kaplan-Meier tool's
  default censoring value) and Data set (text); empty and masked cells and rows without a time are left out, a cell
  other than 0 or 1 is refused with the data set and row. Then the Kaplan-Meier report of those columns (Statistics >
  Survival Analysis defaults: quartiles, mean, survival curves graph; log-rank test and the group column when there
  are two or more data sets) on a sheet of its own, shown, with its graph in front. One undo step, "Kaplan-Meier of
  Survival Data Sets".
- **Summarize and Plot Mean +/- SEM (T590):** the same as Mean +/- SD, but the SEM column is the Y error column (the
  SD column Disregard), so the graph's error bars are the SEMs.
- **Column Statistics of Data Sets (T618, as Prism's column statistics):** the pooled values sheet of Compare Data
  Sets (one data set is enough here), then Statistics on Columns of its columns with the defaults (N, missing, mean,
  SD, SEM, sum, min, quartiles, median, max) and the 95% confidence limits of the mean, on a sheet of its own, shown.
  One undo step, "Column Statistics of Data Sets".
- **Two-Way ANOVA of Data Sets (Data Set x Row) (T591, as Prism's grouped tables):** a new sheet `Grouped Values`
  (`Grouped Values2` ...) in Origin's indexed layout, one row per replicate value: Data set (factor A), Row (factor
  B: the row's text in the sheet's Label column, else its X value, else "Row k") and Value; missing and masked cells
  are left out. Then the two-way ANOVA report of those columns (Statistics > ANOVA defaults: Tukey, alpha 0.05), with
  the interaction when some cell of the design holds two or more values, on a sheet of its own, shown. Two or more
  data sets and rows are needed. One undo step, "Two-Way ANOVA of Data Sets".
- **Not built:** time roles beyond survival; separate Column and Grouped table kinds with menus of their own (the
  analyses above work on any sheet's data sets).

## 14. Suggested Rust data model (P0)

```
Project { folders: Tree<Folder> }
Folder  { name, windows: Vec<Window> }
Workbook { short_name (<=13), long_name, sheets: Vec<Sheet> }
Sheet   { name, comment, columns: Vec<Column>, label_rows_visible, cell_notation: bool }
Column  { short_name (<=18), long_name, units, comment, params: Vec<String>,
          user_params: Vec<(String,String)>, designation: Desig,
          format: ColFormat, display: DisplayOpts, data: ColData,
          formula: Option<ColFormula>, sampling: Option<(f64,f64)>, mask: bitset }
ColData = F64(Vec<f64>) | Text(Vec<String>) | Mixed(Vec<Cell>)   // Cell = Num | Text | Empty
Desig   = X | Y | Z | XErr | YErr | Label | Disregard | Group | Subject
ColFormula { before_script, expr, row_from, row_to, recalc: None|Auto|Manual }
```
Empty cell and "missing" (NaN) should be distinct states, both displayed as blank / "--" respectively.

## Unknowns that need a check against running Origin

1. Exact default new-sheet shape (row count shown, label rows shown, number of columns).
2. Whether book short names allow underscores; behavior when a derived name collides.
3. Sheet name limit (32 or 64).
4. Precise semantics of Recalculate Auto on dependent-column cycles and when columns are appended later; whether the row range "auto" includes appended rows.
5. Which formula functions exist under each name (items tagged [I]), the exact meaning of `%` and of `sd` vs `stddev`, and behavior of missing values inside `mean`, `total`, `stddev` (expected: skipped).
6. Format code numbering between LabTalk `wks.col.format` (1..) and Origin C (0..) in this version.
7. Mask storage and its propagation to plots and exports.
8. Sparklines and sampling interval details (P2).

## Empty cells, cell formulas and small numbers of imported sheets (T744, 2026-12-22)

- A cell of a Text & Numeric column that was never filled or was cleared is an **empty text** and shows nothing; a missing **number** shows `--`.
  Both count as missing. The `.argos` and `.opj` writers keep the difference.
- Text cells that start with `=` are cell formulas; after the import they are worked out like formulas typed in. One that cannot be read stays a text.
- General numbers below 0.001 are shown in scientific notation (`1.23E-4`).
- Units that bring their own brackets (`[g]`, `(g)`) get no second pair in an axis title.
- The shown label rows, the active sheet, the looks of cell ranges and custom number formats of columns made by formulas come from the file like those of
  any other column (opj-format.md 14.7).

## What goes with a project when another one is opened (T824, T825)

New, Open, a sample project and Recover start with the Project Explorer at the root with nothing highlighted and an
empty search box and nothing selected in the Object Manager. OriginLab documents that the Results Log is saved with the
project: Argos saves it in the `.argos` file (also in autosave and recovery copies, and in a companion that is written
anyway; see `docs/spec/project-file-format.md`, "Results Log"), and it comes back on Open and Recover. New, Open of
another project, Sample and Duplicate without Data empty it. The Messages Log is the program's and stays. The
explorer's sort order and its Subfolders tick stay (Argos's choice; Origin's behaviour is not measured).
