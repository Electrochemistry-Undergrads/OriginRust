// Our own Origin C helper for T328: writes Origin's own smoothings of column B (the end stretches of
// `m` rows each, joined, or the whole column when m = 0) into new columns of the active sheet, using
// the documented ocmath_smooth and ocmath_adjave_smooth (ocmath.h).
#include <Origin.h>

static void addcol(Worksheet &wks, const vector<double> &v)
{
	int c = wks.AddCol();
	Dataset ds(wks, c);
	ds.SetSize(v.GetSize());
	for (int i = 0; i < v.GetSize(); i++)
		ds[i] = v[i];
}

double sheaf_smooths(int m)
{
	Worksheet wks = Project.ActiveLayer();
	Dataset dy(wks, 1);
	int n = dy.GetSize();
	vector<double> v;
	if (m <= 0)
		for (int i = 0; i < n; i++) v.Add(dy[i]);
	else
	{
		for (int i = 0; i <= m; i++) v.Add(dy[i]);
		for (int j = n - 1 - m; j < n; j++) v.Add(dy[j]);
	}
	int k = v.GetSize();
	addcol(wks, v);
	int count = 0;
	// ocmath_smooth adjacent averaging: (left, right) windows, boundaries NONE..ZERO
	int lr[8] = {2, 2, 3, 3, 2, 3, 1, 3};
	int rr[8] = {2, 3, 2, 3, 2, 3, 2, 2};
	for (int w = 0; w < 6; w++)
		for (int b = 0; b < 6; b++)
		{
			vector<double> s(k);
			int rc = ocmath_smooth(k, v, s, lr[w], SMOOTH_ADJAVE, b, rr[w]);
			if (rc != 0) s = -999;
			addcol(wks, s);
			count++;
		}
	// ocmath_adjave_smooth with nLeftRightPts 2, 3 and weights
	for (int p = 2; p <= 3; p++)
		for (int b = 0; b < 6; b++)
			for (int wt = 0; wt <= 1; wt++)
			{
				vector<double> s(k);
				int rc = ocmath_adjave_smooth(v, s, k, p, b, wt);
				if (rc != 0) s = -999;
				addcol(wks, s);
				count++;
			}
	return count;
}
