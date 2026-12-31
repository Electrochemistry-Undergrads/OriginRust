# T795 Gage study

## Status

Built: gage R&R (crossed by ANOVA and by Xbar and R, nested), Type 1 study, and linearity and bias, with a window, the
command line, MCP and graphs. Not measured in Origin: the app is newer than Origin 2016.

## Size

L

## Goal

Statistics > Statistical Process Control > Gage Study..., `argos analyze gage`, and the MCP `analyze` tool `gage`. Spec:
`docs/spec/statistics.md`, section 60.

## Origin facts

- Formulas: OriginLab's published page "Algorithm for Gage Study" (docs.originlab.com/app/algorithm-gg).
- Printed results: the pictures of "Tutorial for Gage Study" (app/tutorial-gg: crossed, nested, Type 1, linearity by
  sample ranges) and of the Gage Linear Bias tutorial (linearity by sample SD). The pictures print far more than the text.
- The page contradicts its own printed reports twice. The average bias of the SD method has T 3.10778, the formula for
  several parts gives 0.31078; Argos follows the report: s / sqrt(all measurements). And the nested operator test has 27
  denominator degrees of freedom, (r - 1) s, not (r - 1)(s - 1).
- The text of the tutorial prints the Type 1 p value as 0.2969, its picture as 0.29659. The picture is right for its mean,
  SD and count.
- The degrees of freedom of the range method are not on the page. All printed p values fit 4.7 (6 measurements of one part)
  and 31.5 (7 parts), the values that `d2 / d2* = c4(nu + 1)` gives with one decimal.

The window, the sheet layout and the graphs are Argos's own.

## How it was checked

- `crates/calc/tests/it/gage_printed.rs`: every number of the five printed reports, to half a unit of the last printed
  place (three F values of the crossed report get the rounding of their printed inputs, p values also 2e-5 relative). Each number was read from the enlarged picture and checked against the others of its table (bias against %Bias, p
  against T and its degrees of freedom, the averages against their rows). The spec has the table of what goes in and what
  comes out. The tutorial's data are not in the repository: the inputs are printed sums of squares, or our own
  readings with the mean and the scatter that a printed row gives.
- `crates/calc/tests/it/gage_reference.rs`: independent references (numpy and scipy, `tools/gage-ref.py`) on our own data
  (`crates/calc/tests/data/gage/`).
- `crates/calc/tests/it/gage_edges.rs`: refusals, row order, offsets and scales, clipping, historical SD, and bias data
  that hold only rounding (the same bias everywhere, biases exactly on a line, a mean bias of 0).
- `crates/core/src/analysis/gage.rs`, all through `Project::analyze`: text and numeric factors, row order, missing values,
  the refusals with the names of the sheet, the notes, several parts at one reference (scipy), the names on the axes and
  in the sheet, the zero line and the means of the bias graph, the %Tolerance bars.
- `crates/plot/tests/it/gage_graphs.rs`: no legend covers a point, line or bar, in nine studies as they are drawn.
- `crates/cli/tests/it/gage_study.rs`, `crates/mcp/tests/it/analyze_bridge.rs` and `crates/app/src/app/ui_tests.rs`: the
  command line, the same numbers through MCP, and the window with its choice of the study and one undo step.

## What it does now

- Menu: Statistics > Statistical Process Control > Gage Study... (with Control Chart, Rare Event Chart (G/T), Process
  Capability and Acceptance Sampling; Stability Study stays under Statistics).
- Window: Type (five choices), study multiplier and tolerance (not for linearity), historical SD (crossed and nested
  only), interaction level (crossed ANOVA only), Type 1 reference, K%, resolution, linearity process variation and range
  method, and a "Draw the graphs of the study" box. Each study shows only the options it uses.
- Sheets: "GageRR", "GageType1" or "GageLinearity" as the main sheet; "GageANOVAAll", "GageANOVA", "GageBias". The first
  note names the columns by role (part, operator, measurement; or part, reference, measurement).
- Graphs: components of variation with the groups Gage R&R, Repeat, Reprod and Part-to-Part as named ticks (a third
  series %Tolerance when a tolerance is given); measurements by part and by operator with the means; the part-by-operator
  interaction (crossed only, one line per operator); Type 1 run chart with the reference and the lines at 10 % of the
  tolerance on either side; linearity bias with the regression line, the zero line and the mean bias of each reference.
- Groups are sorted (numbers by value, text alphabetically). An axis names as many as fit, at most 20; the sheet lists all
  names. The vertical axis leaves room for the legend above the data.
- Errors name the part and the operator as they stand in the sheet, not their positions.
- Rounding of the measurements is no slope, no S and no bias; a test that cannot be done is a missing value with a note.
- One undo step per run.

## Own choices

- The report wins over the page's formula where they differ (see above). Several parts at one reference value: the same rule,
  pooled SD over the square root of all measurements there; no printed example has this case.
- The number of distinct categories is floor() of the ratio.
- A historical SD replaces the total SD, only when it is larger than the gage SD; the part SD then follows from it. This is
  the page's rule.
- Unbalanced designs and studies with a single trial are refused with the reason.
- A reference value whose parts have a single measurement each refuses the whole linearity study.
- The range method needs the same number of measurements for every part of the study.
- The default repeatability method is the sample SD; in Origin's window Sample Range is selected.

## Left

- One-sided tolerance (only an upper or only a lower limit): Origin's window has it, the page gives no formula for a
  one-sided tolerance. Not built rather than guessed.
- Origin's R chart and Xbar chart by operator, box plots by operator, the confidence band, the %Linearity and %Bias bars,
  and the gage name, date and comment fields.
- An interaction graph has six colours: with more than six operators they repeat.
- d2* comes from numerical integration (Hartley's formula), not from AIAG's printed table of two or three decimals.
- Expanded, attribute and agreement studies are not built.
