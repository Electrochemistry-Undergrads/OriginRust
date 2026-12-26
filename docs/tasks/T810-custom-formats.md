# T810: Custom numeric formats

**Status:** done 2026-12-26.
**Size:** L.

## Goal

Origin's format strings in Column Properties, in the tick labels of an axis, in `text()` and in the import of projects.
Before, only digit codes (`.2`, `*3`, `S.2`, `E*3`) were kept on import and `text()` gave the general form for the rest.

## Origin facts

- OriginLab's published page "Custom Numeric Formats" (labtalk/ref/origin-formats) with one worked result per code.
- Degree letters `D[<space>]M[S][F][n]`: labtalk/guide/numeric-string-conversion, four results. Its letters and the
  `DMF` of the formats page do not agree; `DMF` alone keeps the seconds of the formats page.
- Date and time letters: labtalk/ref/date-and-time-format-specifiers.
- Origin's measured numbers (suite `expr_text`): `##`, `#.##`, `S*3`, `S.2`, `E.2`, `*0`, `*16`, `.15`, `%`, `0.00`,
  `abc`.

## How it was checked

- `crates/expr/src/numfmt/tests.rs`: every example of the page. One differs: the page prints 26 seconds for a time that
  is 18:04:36.58 (Argos writes 37, and `:36:58` with `##`). The page's raised exponents are plain characters in its text
  copy. The four degree results of the conversion guide are a test too. The fractions are compared with Python's `Fraction.limit_denominator` on 40 random values.
- `expr_text`: the cases that waited for custom formats now pass. Left as known: `.15` (some 17th digits) and `D*3`
  (Origin writes a control character).
- A custom format on every axis scale, percentages rounded on the decimal number, powers near a whole power, the Excel
  export and the other readers of a format: one test each.
- Last recheck: `TDDD:HH`, `TDDD:HH:mm:ss:##`, `T12`, `THH:mm "Day"` are not calendar dates and `Dyyyy-MM-dd`, `D0`,
  `D6` are (numfmt `only_a_d_form_is_a_calendar_date`); a stability study with `TDDD:HH` gives the result of `T12` and
  of General (`an_elapsed_time_with_days_is_a_duration_as_t12_is`); an Excel export of `TDDD:HH` writes `[hh]:mm:ss`
  with no date warning (`an_elapsed_time_with_days_is_written_as_a_duration_not_a_date`); an axis with `THH:mm:ss.##`
  at 15 s and `THH:mm:ss.###` at 0.1 s, and a straight line's label at 15 s, read back the seconds
  (`a_custom_time_format_on_a_day_number_axis_keeps_the_fraction_of_a_second`, `a_custom_time_of_day_on_the_axis_keeps_the_seconds_of_a_line`);
  Insert Variables puts a custom date or elapsed-time column's sheet index as text, and a custom CM or CD column's index as a
  number is not a month (`an_index_is_a_number_but_never_a_date_a_month_or_a_weekday`, `a_named_cell_of_a_custom_month_or_weekday_gives_its_name`).
  Every place that sorts columns by their format was looked through; all ask one function now
  (`the_meaning_of_a_format_is_that_of_its_form`). The labels of an axis over a custom column are those of the built-in
  format of the same look for spans from 4 seconds to 20 days
  (`a_custom_date_column_as_x_has_the_labels_of_the_built_in_one_at_every_span`), also with special ticks, a step after a
  break, labelled minor ticks and a discrete axis (`..._with_other_ticks`), and every changed format tells its ticks
  apart (`ticks_that_a_date_or_time_format_cannot_tell_apart_get_another`).
  Tried with the command line program: two days of data every two hours, the date column of the saved project set to
  `Dyyyy-MM-dd`, `D0`, `THH:mm` and `DMMM`; the axis shows `2026-11-01 12:00` and so on, no label twice.
  Minor ticks and the ticks after a break of a custom time axis (`a_custom_time_format_keeps_the_seconds_of_minor_ticks_and_of_ticks_after_a_break`),
  and an X column in a custom date format (`a_custom_date_column_as_x_gives_its_own_date_labels`).
- Save and load of `.argos`, a made column record of the import, an SVG with tick labels in pi and percent, two UI tests,
  an MCP formula. Pictures of a sheet and a graph in the app.

## What it does now

- Column Properties: Display > Custom Display, a Custom Format box with a sample. A string that cannot be read shows why
  and OK does not close the window.
- Axis dialog, Tick Labels: Display > Custom. An unreadable string shows why and the last good format stays.
- `text()` and `format()` take every form. Formulas are how the CLI and MCP use them; neither sets column or axis
  formats.
- One function, `NumberFormat::meaning`, says what the numbers of a column are, for built-in and custom formats alike:
  number, date, date and time, time (of day or elapsed), month or weekday. The stability study, the straight line's value
  label, the Rise Time gadget, Reduce by Group, Insert Variables, Go To's Column Browser and a cell's own number format use it.
  The test is the parsed form: `TDDD:HH` (elapsed days) is a time, like `T12`. Tick labels of a custom date or time
  format keep the full digits of a Julian day (`THH:mm:ss.##` is right at 15 s), on the major ticks, the minor ticks
  and the ticks after an axis break (one helper, `ticks::on_dates`, decides it for every tick set). An X column in a
  custom date format is drawn with that format; where the ticks are closer than it can show (`Dyyyy-MM-dd` over two
  days), the labels follow the rule of a built-in date column and show the time of day, with the date in front when
  the ticks cover more than one day. The label writer gets the step of the axis, not differences of tick values (a
  drawing-only `TickFormat::Column`). A discrete axis over dates, whose ticks are the data, shows the time that the
  values have; this also changes a built-in label (daily points at noon read `2026-11-01 12:00`, before `2026-11-01`).
  A format typed for the axis itself stays as typed. Format Cells shows an imported cell's format as `Custom: ...`.
- Excel export writes dates and the simple forms as Excel number formats and names the columns it cannot write so.
- The project stores the string. An `.opju` column keeps its custom format; an unreadable one gives General and a
  warning. An older Argos build cannot open a project that uses a custom format.
- The number writers (rounding, scientific, engineering) moved from `argos-core` to `crates/expr/src/digits.rs`, so
  that both share them. Engineering of a subnormal number no longer panics.
- The app adds egui's fixed-width font as a last fallback, for the raised minus sign where Segoe UI is not installed.

## What is left

- Export to `.opj` does not write a custom format (a tick label one is named in the export notes).
- Column alignment `.n?,` is refused. A `pi` column takes typed values as they are, not as multiples of pi.
- Custom Display of the Time and Date formats of Column Properties (use `D<format>` under Numeric).
- Not measured: see the list in `docs/spec/expression-language.md`, "Custom numeric formats". Also how Origin draws
  the tick labels of each form (only the worksheet results are published), and what it writes on an automatic axis whose
  ticks are closer than the column's date format shows (Argos follows its own rule for built-in date columns).
