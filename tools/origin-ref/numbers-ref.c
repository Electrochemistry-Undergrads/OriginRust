// Our own Origin C helpers for the case files of numbers that had never been compared with Origin
// (cases/percentiles.json, cases/linfit_lib.json, cases/linfit_xerr.json). Each function reads columns of a
// worksheet, calls one documented library function and writes what it returns into one column of the same sheet.
// Nothing here is copied from OriginLab code.
#include <Origin.h>
#include <ocStats.h>

// Origin's flag arguments arrive as numbers; a missing number means "not set".

static void put_column(Worksheet& wks, int col, const vector& v)
{
	while (wks.GetNumCols() <= col)
		wks.AddCol();
	Column cc(wks, col);
	vectorbase& d = cc.GetDataObject();
	d = v;
}

static bool sheet_column(Worksheet& wks, int col, vector& v)
{
	if (wks.GetNumCols() <= col)
		return false;
	Column cc(wks, col);
	v = cc.GetDataObject();
	return true;
}

// ocmath_percentiles of column A (missing values left out) at the percents of column B, written to column C.
int argos_um_percentiles(string sWks, int nInterpolate)
{
	Worksheet wks(sWks);
	if (!wks)
		return -1;
	vector a, b, data, per;
	sheet_column(wks, 0, a);
	sheet_column(wks, 1, b);
	for (int ii = 0; ii < a.GetSize(); ii++)
		if (!is_missing_value(a[ii]))
			data.Add(a[ii]);
	for (int jj = 0; jj < b.GetSize(); jj++)
		if (!is_missing_value(b[jj]))
			per.Add(b[jj]);
	data.Sort();
	vector out;
	out.SetSize(per.GetSize());
	int nErr = ocmath_percentiles(data, data.GetSize(), per, per.GetSize(), out, nInterpolate);
	put_column(wks, 2, out);
	return nErr;
}

// Keeps the rows where x, y and (when weighted) the weight are numbers, as Origin's fitting tools do before
// they call the library; returns how many are left.
static int complete_rows(vector& x, vector& y, vector& w, bool bWeighted)
{
	vector kx, ky, kw;
	for (int ii = 0; ii < x.GetSize() && ii < y.GetSize(); ii++)
	{
		if (is_missing_value(x[ii]) || is_missing_value(y[ii]))
			continue;
		if (bWeighted && is_missing_value(w[ii]))
			continue;
		kx.Add(x[ii]);
		ky.Add(y[ii]);
		if (bWeighted)
			kw.Add(w[ii]);
	}
	x = kx;
	y = ky;
	w = kw;
	return x.GetSize();
}

static void add_param(vector& out, const FitParameter& p)
{
	out.Add(p.Value);
	out.Add(p.Error);
	out.Add(p.tValue);
	out.Add(p.Prob);
	// The limits as their middle and half width: the half width holds Origin's t quantile, which is compared
	// with its own tolerance.
	out.Add((p.LCL + p.UCL) / 2);
	out.Add((p.UCL - p.LCL) / 2);
	out.Add(p.Dependency);
}

static void add_stats(vector& out, const RegStats& s, const RegANOVA& a)
{
	out.Add(s.N);
	out.Add(s.DOF);
	out.Add(s.ReducedChiSq);
	out.Add(s.SSR);
	out.Add(s.Correlation);
	out.Add(s.Rvalue);
	out.Add(s.RSqCOD);
	out.Add(s.AdjRSq);
	out.Add(s.RMSESD);
	out.Add(s.NormResiduals);
	for (int ii = 0; ii < 3; ii++)
	{
		out.Add(a.AnovaTable[ii].DOF);
		out.Add(a.AnovaTable[ii].SSq);
		out.Add(a.AnovaTable[ii].MeanSq);
	}
	out.Add(a.Fvalue);
	out.Add(a.Pvalue);
}

static void set_options(LROptions& o, int nWeight, int nChi, double dConf, double dFixI, double dFixS)
{
	o.FixSlope = !is_missing_value(dFixS);
	o.FixSlopeAt = o.FixSlope ? dFixS : 0;
	o.ErrBarWeight = nWeight;
	o.UseReducedChiSq = nChi;
	o.Confidence = dConf;
	o.ApparentFit = false;
	o.FixIntercept = !is_missing_value(dFixI);
	o.FixInterceptAt = o.FixIntercept ? dFixI : 0;
	o.IWTreatment = 0;
	o.Replacement = 0;
}

// ocmath_linear_fit of columns A, B with the weights or errors of column C (nWeight 0 none, 1 direct,
// 2 instrumental), the fixed intercept and slope (missing = free); the numbers go to column D.
int argos_um_linfit(string sWks, int nWeight, int nChi, double dConf, double dFixI, double dFixS)
{
	Worksheet wks(sWks);
	if (!wks)
		return -1;
	vector x, y, w;
	sheet_column(wks, 0, x);
	sheet_column(wks, 1, y);
	if (nWeight > 0)
		sheet_column(wks, 2, w);
	// The library takes weights: for instrumental weighting it is given 1 / error^2.
	if (nWeight == 2)
		for (int kk = 0; kk < w.GetSize(); kk++)
			w[kk] = 1 / (w[kk] * w[kk]);
	int n = complete_rows(x, y, w, nWeight > 0);
	LROptions o;
	set_options(o, nWeight, nChi, dConf, dFixI, dFixS);
	FitParameter fp[2];
	RegStats rs;
	RegANOVA an;
	int nErr;
	if (nWeight > 0)
		nErr = ocmath_linear_fit(x, y, n, fp, w, w.GetSize(), &o, &rs, &an);
	else
		nErr = ocmath_linear_fit(x, y, n, fp, NULL, 0, &o, &rs, &an);
	vector out;
	add_param(out, fp[0]);
	add_param(out, fp[1]);
	add_stats(out, rs, an);
	put_column(wks, 3, out);
	return nErr;
}

// ocmath_polynomial_fit of order nOrder of columns A, B with column C as weights, numbers to column D:
// seven per coefficient, then the statistics and the ANOVA table.
int argos_um_polyfit(string sWks, int nOrder, int nWeight, int nChi, double dConf, double dFixI)
{
	Worksheet wks(sWks);
	if (!wks)
		return -1;
	vector x, y, w;
	sheet_column(wks, 0, x);
	sheet_column(wks, 1, y);
	if (nWeight > 0)
		sheet_column(wks, 2, w);
	// The library takes weights: for instrumental weighting it is given 1 / error^2.
	if (nWeight == 2)
		for (int kk = 0; kk < w.GetSize(); kk++)
			w[kk] = 1 / (w[kk] * w[kk]);
	int n = complete_rows(x, y, w, nWeight > 0);
	LROptions o;
	double dNone = NANUM;
	set_options(o, nWeight, nChi, dConf, dFixI, dNone);
	FitParameter fp[32];
	RegStats rs;
	RegANOVA an;
	int nErr;
	if (nWeight > 0)
		nErr = ocmath_polynomial_fit(n, x, y, w, nOrder, &o, fp, nOrder + 1, &rs, &an);
	else
		nErr = ocmath_polynomial_fit(n, x, y, NULL, nOrder, &o, fp, nOrder + 1, &rs, &an);
	vector out;
	for (int ii = 0; ii <= nOrder; ii++)
		add_param(out, fp[ii]);
	add_stats(out, rs, an);
	put_column(wks, 3, out);
	return nErr;
}

// ocmath_linear_fit_xyerror_york2003 of columns A, B with the x errors of column C and the y errors of column D
// (the arguments the header calls weights take the errors themselves), correlation of the errors zero; the
// numbers go to column E. The library leaves the R-square fields empty.
int argos_um_xerr_fit(string sWks, double dConf)
{
	Worksheet wks(sWks);
	if (!wks)
		return -1;
	vector x, y, sx, sy;
	sheet_column(wks, 0, x);
	sheet_column(wks, 1, y);
	sheet_column(wks, 2, sx);
	sheet_column(wks, 3, sy);
	int n = x.GetSize();
	vector r;
	r.SetSize(n);
	for (int ii = 0; ii < n; ii++)
		r[ii] = 0;
	FitParameter fp[2];
	RegStats rs;
	double cov[4], corr[4];
	int nErr = ocmath_linear_fit_xyerror_york2003(x, y, sx, sy, r, n, fp, &rs, cov, corr, 2, 2, 500, dConf);
	vector out;
	add_param(out, fp[0]);
	add_param(out, fp[1]);
	out.Add(rs.N);
	out.Add(rs.DOF);
	out.Add(rs.ReducedChiSq);
	out.Add(rs.SSR);
	put_column(wks, 4, out);
	return nErr;
}
