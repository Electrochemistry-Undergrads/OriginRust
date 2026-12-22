# T514: Manhattan group names on the X axis

This follows [T362](T362-manhattan-plot.md) and [T505](T505-manhattan-look.md).
The graph behavior is specified in [statistics 33](../spec/statistics.md#33-manhattan-plot-t362-origin-2017-app-not-measured).

The X axis of a new Manhattan plot labels each group at the midpoint of
the positions actually plotted for it, after the cumulative offset and
optional gap. Numeric groups are labeled with their group numbers.
Text group names may include spaces. Groups with the same midpoint
share one tick with both names.

The graph uses its existing Special Ticks list for the positions and
labels. Remove all entries to restore automatic ticks. Argos projects
and OPJ companions preserve the labels. A bare OPJ save reports them
under its existing special-tick omission.

Origin's Manhattan app uses chromosome values as X-axis labels by
default. The app requires Origin 2017 or later. The midpoint rule
describes Argos's implementation. [OriginLab Manhattan Plot app](https://www.originlab.com/FileExchange/details.aspx?fid=324)

Core tests cover numeric groups, separation by a gap and coincident
text labels. Plot tests cover explicit tick positions, range filtering
and automatic ticks after the list is emptied.
