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

## How it was checked

- The help's example (minimum 7.5, maximum 10.5, increment 0.6) gives the legend of its picture, letter for letter.
  Its data file is not here, so counts were not compared.
- The table against `numpy.histogram2d` on directions and speeds with values on sector and band edges.
- Pictures from `argos plot` and the window (`argos-app FILE --show windrose:B`) looked at beside the published ones.
- Core, plot, CLI, MCP and UI tests; a graph saved without the new fields still draws as before.

## Left

- The options of an existing graph cannot be changed (plot again). The sheet is not recalculated with the data.
- No Graph Template or row range in the window; the calm circle is 15 %.
- Not measured in Origin: every option, what Origin counts as calm with a minimum above 0, the subtotal layout,
  colours after the sixth band.
