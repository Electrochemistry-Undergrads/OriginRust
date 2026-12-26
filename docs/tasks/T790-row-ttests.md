# T790: Two-Sample and Pair-Sample t-Test on Rows

**Status:** done 2026-12-25.
**Size:** S.

## Goal

Statistics > Hypothesis Testing had no t-test on rows, although Origin 2016's menu has two (`docs/spec/statistics.md`,
section 21.1).

## Origin facts

From OriginLab's published help (describes the newest Origin): the X-Functions `rowttest2` and `rowttestpair`, the pages
"The Two Sample T-Test on Rows Dialog Box", "The Pair-Sample T-Test on Rows Dialog Box" and "T-Tests on Rows". Only the
menu place was measured.

## How it was checked

- t, DF and p of rows with gaps against scipy `ttest_ind` (equal and unequal variance, three alternatives) and
  `ttest_rel`.
- Three rows of the picture on the Row t-tests page come out as printed there, within the rounding of its inputs.
- A row gives the same numbers as the column t-test of the transposed data.
- 20 000 rows of 8 columns run within the test's limit of 5 s.
- Rows of constant numbers that are not exact in binary give empty cells, not a huge t; masked cells and row ranges are
  left out.
- A CLI test, a UI test that clicks both windows through the menu, and a picture of the two-sample window.
- MCP tests call the tool without `show`, two-sample and paired, and compare with the call that names t and p.
  A list option's default has to be written as separate values (`default_values`), or MCP receives it as one text;
  a test now checks every option. `quantreg` had the same fault with `quantiles` and is mended too.

## What it does now

See section 21.6 of the spec. In short: two new menu items and windows, one test per worksheet row, new columns at the
end of the sheet, `argos analyze rowttest` and the same through MCP.

The dialog page and the X-Function page name the columns differently; the long names follow the dialog page, which says
what the columns are called.

## Left

- Which way Origin's Significant flag goes: its text says 1 is significant, its picture shows the reverse.
- What Origin writes for a row without spread, and the column names of the paired tool.
- Recalculate Auto and Manual, as for Statistics on Rows.
