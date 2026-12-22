# T759: Stability studies with dates as times

**Status:** done 2026-12-22 (cloud session, found in [T748](T748-independent-maths-check.md)). Not measured in Origin.
**Size:** S. **Spec:** statistics 38.

## Goal

A stability study (ICH Q1E, [T368](T368-stability-study.md)) with a date or date-time column gives the shelf life since the
start of storage and the expiry date.

## Origin facts

None. The tool is Argos's own design after ICH Q1E.

## What was wrong

- Time 0 was the day 0 of the date numbers, some 6700 years before the study. With both limits the bound had left them
  there, and the study was refused ("already beyond a limit at time 0"). With one limit it gave a shelf life of 2461277.
- Batches that started on different days were compared on the same calendar day, not at the same age. Three batches with
  one common line got three intercepts and three shelf lives.
- The result sheet dropped the units of the table.
- The search for the shelf life ended at 10 for a study whose times are all 0 or negative, whatever the unit.

The 2000 steps of the search grid lost nothing: the distance to the limit is concave in time, so it cannot dip below 0 and
come back. The grid is gone; one look at the end and a bisection give the same root.

## What it does now

- Date or date-time column: days since the batch's own first date, columns Start date and Expiry date, dates on the
  graph axis, a note with the rule. Spec section 38 has the details.
- Any other column: time 0 as before. A note, and the refusal, say so when the times lie farther from 0 than the study is
  long.
- The lines are fitted about the mean response: batches with one and the same constant value are pooled.

## How it was checked

- 5000 random studies through `argos analyze stability` against closed forms in mpmath (50 digits), shelf life as the
  root of the quadratic: 1 to 4 batches of 3 to 9 times, all three models, one or two limits, dates, date-times, plain
  times (units 1e-12 to 1e12, far from 0, negative), responses in units 1e-12 to 1e12 and on levels up to 1e7, shuffled
  rows, missing responses, batches with different starts. Model, p-values, intercepts, slopes, shelf lives, expiry dates
  and refusals all agree (shelf lives to 1e-7).
- The build before the change on the same plain times: the same numbers to 1e-9. It differs only for responses on a level
  of 1e4 or more, where the old numbers were up to 4e-5 off and the new ones are within 2e-8 of mpmath.
- 1000 more studies with negative times: the same again, except that the search now ends at 10 times the time farthest
  from 0, so some shelf lives that were left empty are found, and in tiny units some beyond that end are left empty.
- Constant data, exact lines, blank dates, batches and responses, leap days, dates before 1900, date columns in other
  formats, and the graph and sheet in the exported picture and text.
- Tests: `crates/calc/src/stability.rs`, `crates/core/src/analysis/stability.rs`,
  `stability_study_with_dates_from_the_command_line` (CLI), `analyze_gives_dates_as_text` (MCP). The references of T368
  (`stability_reference.rs`) and T748 pass unchanged.

## Left

- Batches that lie exactly on parallel lines have a residual of rounding noise only, and it decides the p-values and the
  model. The shelf lives are the same whichever model is taken.
- Date-times are stored as days with about 40 microseconds of resolution: the slope of a study of half a day has 7 right
  digits.
- A clock-time column (`HH:mm`) counts from midnight. Make it a date-time column, or use the time since the start.
- The expiry date is the statistical one. The extrapolation limits of ICH Q1E are not applied (see T368).
