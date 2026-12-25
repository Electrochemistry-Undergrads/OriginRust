// Our own Origin C helper for T333: calls Origin's auto_find_baseline_anchor_points (OriginLab\curve_utils.c,
// which must be loaded first) with the Peak Analyzer's Auto settings (2nd Derivative, smoothing 3,
// threshold 0.05) on columns A (X) and B (Y) of the active sheet and writes the anchors into columns
// C and D.
#include <Origin.h>
#include <..\OriginLab\curve_utils.h>

double argos_anchors(int npts)
{
	Worksheet wks = Project.ActiveLayer();
	Dataset dx(wks, 0), dy(wks, 1);
	int n = dx.GetSize();
	vector x(n), y(n), bx, by;
	for (int i = 0; i < n; i++)
	{
		x[i] = dx[i];
		y[i] = dy[i];
	}
	bool ok = auto_find_baseline_anchor_points(x, y, bx, by, npts, AUTO_FIND_BASELINE_ADJAC_AVER, 3, 0, 0.05);
	while (wks.GetNumCols() < 4)
		wks.AddCol();
	Dataset ox(wks, 2), oy(wks, 3);
	ox.SetSize(bx.GetSize());
	oy.SetSize(bx.GetSize());
	for (int j = 0; j < bx.GetSize(); j++)
	{
		ox[j] = bx[j];
		oy[j] = by[j];
	}
	return ok;
}
