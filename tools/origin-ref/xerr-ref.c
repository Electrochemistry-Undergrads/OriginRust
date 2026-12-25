// Our helper for the case suite linxerr: the public library call that Origin's linear fit with X error
// (York, its default method) makes. Loaded with run.LoadOC.
// flags: 1 = use the X errors (column 3), 2 = use the Y errors (column 4). nWhat picks the returned number.
#include <Origin.h>
// flags: 1 = use X errors, 2 = use Y errors. nWhat picks the returned number.
double argos_york(int nFlags, double dR, double dLevel, int nWhat)
{
	Worksheet wks = Project.ActiveLayer();
	Dataset dx(wks, 0), dy(wks, 1), dex(wks, 2), dey(wks, 3);
	vector x, y, ex, ey;
	x = dx; y = dy; ex = dex; ey = dey;
	int n = x.GetSize();
	vector vr(n);
	vr = dR;
	FitParameter fp[2];
	RegStats st;
	matrix mc(2,2), mr(2,2);
	int rc;
	double* px = NULL;
	double* py = NULL;
	if(nFlags & 1) px = ex;
	if(nFlags & 2) py = ey;
	rc = ocmath_linear_fit_xyerror_york2003(x, y, px, py, vr, n, fp, &st, mc, mr, 2, 2, 500, dLevel);
	vector v(27);
	v[0] = rc;
	v[1] = fp[0].Value; v[2] = fp[0].Error; v[3] = fp[0].tValue; v[4] = fp[0].Prob; v[5] = fp[0].LCL; v[6] = fp[0].UCL;
	v[7] = fp[1].Value; v[8] = fp[1].Error; v[9] = fp[1].tValue; v[10] = fp[1].Prob; v[11] = fp[1].LCL; v[12] = fp[1].UCL;
	v[13] = st.N; v[14] = st.DOF; v[15] = st.ReducedChiSq; v[16] = st.SSR; v[17] = st.Correlation; v[18] = st.Rvalue;
	v[19] = st.RSqCOD; v[20] = st.AdjRSq; v[21] = st.RMSESD;
	v[22] = mc[0][0]; v[23] = mc[0][1]; v[24] = mc[1][1]; v[25] = mr[0][1];
	return v[nWhat];
}
