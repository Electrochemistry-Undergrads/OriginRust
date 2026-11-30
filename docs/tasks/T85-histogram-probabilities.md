# T85: Histogram + Probabilities (B4 slice)

**Status:** graph shipped 2026-11-19 (Claude Windows "t30-origin", branch `hist-prob-2`, taking over the stale `hist-prob` claim of session fe4b37eb, which held only this brief). The desktop Results Log summary followed 2026-11-28. The 2026-11-29 follow-up matches the stock right axis title and the step positions measured from the Origin 2016 capture. [Graphing](../spec/graphing.md#histogram--probabilities-plot--statistics-t85-2026-11-19-origin-2016-measured-in-the-t85-brief)
**Size:** S-M. **Inventory:** Plot > Statistics > Histogram + Probabilities (1).

## Origin facts (measured 2026-11-16, Origin 2016, scratch `re-workspace/scratch/t85`)

With one Y column of 50 values (2.2 .. 6.4) selected, Plot > Statistics > Histogram + Probabilities
makes a graph with **two layers** (lock icon: the data is made by the command):
- layer 1: the histogram of the column, bars with a red outline and red diagonal hatching on white,
  bins of 0.5 here, X 1..7 (major 2), Y 0..12.5 titled "Counts";
- layer 2: linked to layer 1 in X with a 0..100 Y scale on the right. The blue cumulative line starts
  at the first bin center and its cumulative percentage, then rises at that center to the next
  bin's percentage. The same vertical-first step connects each pair of centers.
- The Results Log gets "Histogram and Probabilities for Book1 col(B)" with Mean, SD, Maximum, Minimum,
  and Size (`hp2-c.png`). OriginLab's published chart shows the right axis title, “Cumulative
  Percent”. [Histogram Probabilities Graph](https://docs.originlab.com/origin-help/histogramprobabilites-graph/)

## Where

A plot kind for the cumulative curve sharing the histogram's bins (`HistogramStyle`), a template that
builds the two layers (the histogram plot and a linked right-Y layer, as Double-Y does), menu item,
CLI template name, tests, graphing spec.
