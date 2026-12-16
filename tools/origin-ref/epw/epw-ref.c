// Our own Origin C helper for T328: calls Origin's documented ocmath_create_baseline_end_weighted_linear
// (ocmath.h) on columns A (X) and B (Y) of the active sheet and writes the baseline X and Y into columns
// C and D. Returns the library's return code.
#include <Origin.h>

double sheaf_epw(double endsize, int method, double smoothwin)
{
	Worksheet wks = Project.ActiveLayer();
	Dataset dx(wks, 0), dy(wks, 1);
	int n = dx.GetSize();
	vector<double> vx(n), vy(n), bx(n), by(n);
	for (int i = 0; i < n; i++)
	{
		vx[i] = dx[i];
		vy[i] = dy[i];
	}
	int rc = ocmath_create_baseline_end_weighted_linear(n, vx, vy, n, bx, by, endsize, method, smoothwin);
	while (wks.GetNumCols() < 4)
		wks.AddCol();
	Dataset ox(wks, 2), oy(wks, 3);
	ox.SetSize(n);
	oy.SetSize(n);
	for (int j = 0; j < n; j++)
	{
		ox[j] = bx[j];
		oy[j] = by[j];
	}
	return rc;
}
