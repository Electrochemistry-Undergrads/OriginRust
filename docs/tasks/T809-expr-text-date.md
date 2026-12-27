# T809: Text, date and logical worksheet functions

**Status:** done 2026-12-25.
**Size:** L.

## Goal

Correct `trim`, `value`, `weekday` and `if` after OriginLab's function reference, and add the logical functions,
dates written as text, weeks, parts and differences of dates, names, and the search functions.

## Origin facts

- OriginLab's pages `labtalk/ref/<name>-func/` and `labtalk/ref/date-and-time-format-specifiers/` (they describe the
  newest Origin).
- Measured in Origin 2016 (`expr_strings`, `expr_date`): `value` of `-1e3 m` is -1, of `1,234`, `12.5v` and `42y`
  missing; `weekday(col(A),1)` counts 1 to 7; `hour(col(A),1)` and `if(1,2)` leave the column empty.

## How it was checked

- The examples printed on the pages, as tests (`crates/expr/tests/it/text_date_functions.rs`).
- Weeks (ISO among them), day of the year, quarters and `datedif` over 1900 to 2100 against Python's `datetime`
  (`crates/expr/tests/fixtures/calendar.py`).
- Origin's measured column formulas (`crates/expr/tests/it/origin_cases.rs`): `value` of texts, `weekday(col(A),1)` and
  `second(col(A),1)` now come out as Origin's. Four cases are newly `known`, because Argos has arguments of the current
  help that Origin 2016 lacks.

## What it does now

- The rules are in [the specification](../spec/expression-language.md), section 3.3.
- Set Column Values lists every new function (Function menu and Find).
- Times written by `date2str` and `time2str` follow the rules measured for the display of Date and Time columns.
- The functions are those of column formulas, so there is no new CLI or MCP command.
- `ifs`, `switch`, `ifna` and `iferror` of numbers also work in fitting functions and function plots.
- `ifna(v,other)$` and `iferror(v,other)$` keep the texts of a text column and write a number with 14 significant
  digits, as OriginLab's picture of `IfNA(A/B,"missing")$` on the `ifna` page shows.

## Left

- Differences from the current help: `value("1,071")` without the second argument is missing (Origin 2016);
  `token` stays Argos's own (Flash Fill uses it); `isempty` cannot tell an empty numeric cell from `--`.
- `time` with the format numbers of Column Properties (`time("002:12","12")`).
- Times and date-times without quotes (`time(20:50:25)`): refused, with a message to write them in quotes.
- Windows regional settings for date texts: the order is MM/dd/yyyy.
- Not measured: the new functions in Origin itself, how `trim` treats spaces between words in Origin 2016, and whether
  `iferror` also catches Origin's own formula errors.
