# T807: Wind Rose - Raw Data: the plot_windrose options, the WindRose sheet, calms, compass names, paddles

**Status:** done 2026-12-25. **Size:** M. **Spec:** graphing 36. **Follows:** T113, T324, T327.

## Goal

Raw Data had fixed settings: 16 sectors, automatic bands, counts. Origin's WindRose sheet, calm count, compass
names and options window were missing.

## Origin facts

- Measured in Origin 2016 earlier (T324, kept as the default): 16 sectors, 16 compass names, the automatic bands,
  counts, the sheet WindRose1 (Bin Centers, one column per band, Calm), "Calms: 0" and the direction column's name.
- OriginLab's published help: x-function `plot_windrose` (variables, example), origin-help "Wind Rose-Raw Data"
  (dialog, calm circle at 15 %, calms are speeds of 0, the WindRose sheet), tutorial "Windrose Graph".

## What it does now

- A window "Plotting: plot_windrose" with sectors, labels, spoke style, minimum and maximum speed, increment or
  bin ends, calm circle, orientation, count or percent, subtotals. OK with the defaults gives the measured graph.
- A WindRose sheet, calms counted apart, compass names (also on Binned Data), "Calms: n", calm circle, paddles.
- `argos plot --wind-*` and the MCP plot tool's `wind_*` style fields.
- Changed for a new graph without any option: speed 0 is a calm and no longer in the first band.
- Wedges are half a sector wide (they touched before), on old graphs too. Paddles follow that width.
- The sheet and the bands take the same rows as the graph (masked and filtered rows, and rows outside the speed
  column's data range, are left out as the graph does).
- Binned Data rows without a numeric direction do not narrow the wedges of the other rows.
- Data with no usable row, and bands too narrow to tell apart, are refused.
- The Wind Rose - Raw Data window closes with the project (New, Open) and counts as an open dialog, like the other
  windows (round 2: it had been left out of `reset_views` and `dialog_open`).
- The `--wind-*` help and the MCP `wind_*` texts say "Wind Rose - Raw Data", since they work only for that type.
- The radius axis of a wind rose without its own step takes the next 1-2-5 step when its labels would touch
  (Argos's choice, spec 36; `wind_rose::radius_step`). Before, a pile of 37 printed 19 labels per half, unreadable.
  The spacing is the one of `LayerGeometry::radius_unit` (radius less calm circle, times the step over the axis
  maximum). Without user limits the maximum is rounded up to a whole new step, and the spacing is tested with
  that maximum. With user limits the limits stay. A log or other non-linear radius axis is left alone. The step
  grows only to a step below the axis maximum (a huge font would otherwise give steps beyond the pile).

## How it was checked

- The help's example (minimum 7.5, maximum 10.5, increment 0.6) gives the legend of its picture, letter for letter.
  Its data file is not here, so its counts were not compared.
- The tutorial "Windrose Graph" prints its 32 raw rows, the dialog settings (16 sectors, 8 labels, increment 4,
  percent, subtotals, no calm circle) and the finished graph. Argos on those rows in a scratch folder: bands
  0 - 4 to >= 20, piles N 6.25 / 9.375 / 15.625 %, NE 6.25 / 9.375, SE 6.25 / 9.375, SSE 3.125 / 6.25 / 12.5,
  W 3.125 / 6.25 / 9.375, "Calms: 0". The picture's wedges agree by eye, and `numpy.histogram2d` gives all 96
  cells of the sheet. The data are not committed. The picture writes "Direction Wind", Argos "Direction".
- The table against `numpy.histogram2d` on directions and speeds with values on sector and band edges.
- Pictures from `argos plot` and the window (`argos-app FILE --show windrose:B`) looked at beside the published ones.
- Core, plot, CLI, MCP and UI tests; a graph saved without the new fields still draws as before.
- Radius labels: a reproduction test (plot, `the_radius_labels_of_a_pile_of_15_to_35_do_not_overlap`) fails before the
  rule and passes after it; the wind rose tests, the CLI and MCP wind rose tests and the window's default test pass.
  Piles of 4 and 6 in one sector (synthetic, no Origin data) give 0 to 5 with step 2 both before and after the rule:
  the rule does not touch them. Origin's 0 to 4.5 and 0 to 6.5 (spec 36) were not reproduced from such piles.

## Left

- The radius for the spacing is the one of the layer's frame, before the page fit makes the graph smaller. On a
  page fitted smaller the labels can touch although the rule let them pass (known, accepted).
- The options of an existing graph cannot be changed (plot again). The sheet is not recalculated with the data.
- No Graph Template or row range in the window; the calm circle is 15 %.
- Not measured in Origin: every option, what Origin counts as calm with a minimum above 0, the subtotal layout,
  colours after the sixth band, whether the bottom note is a count or a percent.
