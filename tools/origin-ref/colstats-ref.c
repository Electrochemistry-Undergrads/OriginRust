// Our own Origin C helper for the Statistics on Columns reference runs (suite colstats_all). The dialog has no
// script call, so the helper asks Origin's public descriptive statistics functions (ocmath_basic_summary_stats,
// ocmath_opt_summary_stats, ocmath_percentiles, ocmath_row_desc_stats_ex) for every quantity the dialog of this
// version offers. Nothing here is copied from OriginLab code.
//
// Input (sheet 1 of the book): column A the data, column B the weights (argos_cs), or one column per input with
// one row per record (argos_rows). Output: a new sheet "R".
#include <Origin.h>
#include <ocmath.h>

static Worksheet result_sheet(string strBook)
{
	Worksheet wks(strBook);
	WorksheetPage pg = wks.GetPage();
	Layer lyOld = pg.Layers("R");
	if (lyOld)
		lyOld.Destroy();
	int nIndex = pg.AddLayer("R");
	Worksheet wksOut = pg.Layers(nIndex);
	return wksOut;
}

// nDiv: 0 DF, 1 N, 2 WDF, 3 WS, 4 WVR (Origin's order). nWeighted: 1 to weight by column B.
// Writes the quantities into column 1 of sheet R in the order of the case file.
int argos_cs(string strBook, int nWeighted, int nDiv)
{
	Worksheet wks(strBook);
	Dataset dsData(wks, 0);
	vector vData;
	vData = dsData;
	vector vWt;
	if (nWeighted)
	{
		Dataset dsWt(wks, 1);
		vWt = dsWt;
		vWt.SetSize(vData.GetSize());
	}
	int nSize = vData.GetSize();
	// The percentiles come first: with the divisor WVR the statistics functions change what a later call sees.
	// Not the 100th: with weights the function returns half the maximum or garbage for it.
	vector vPct = {0, 1, 5, 7, 10, 25, 50, 75, 90, 95, 99};
	vector vQ(vPct.GetSize());
	// The dialog leaves missing values out before it asks for percentiles.
	vector vClean, vCleanWt;
	for (int ii = 0; ii < nSize; ii++)
	{
		if (is_missing_value(vData[ii]) || (nWeighted && is_missing_value(vWt[ii])))
			continue;
		vClean.Add(vData[ii]);
		if (nWeighted)
			vCleanWt.Add(vWt[ii]);
	}
	// With weights the function takes the values in ascending order, each with its own weight.
	double* pCleanWt = NULL;
	if (nWeighted)
	{
		for (int i1 = 1; i1 < vClean.GetSize(); i1++)
		{
			double dV = vClean[i1], dW = vCleanWt[i1];
			int i2 = i1 - 1;
			while (i2 >= 0 && vClean[i2] > dV)
			{
				vClean[i2 + 1] = vClean[i2];
				vCleanWt[i2 + 1] = vCleanWt[i2];
				i2--;
			}
			vClean[i2 + 1] = dV;
			vCleanWt[i2 + 1] = dW;
		}
		pCleanWt = vCleanWt;
	}
	int rc3 = -1;
	if (vClean.GetSize() > 0)
		rc3 = ocmath_percentiles(vClean, vClean.GetSize(), vPct, vPct.GetSize(), vQ, INTERPOLATE_EDF_AVER, pCleanWt);

	// A copy for each call: with the divisor WVR the first function changes the weights it is given.
	vector vWtBasic, vWtOpt;
	vWtBasic = vWt;
	vWtOpt = vWt;
	double* pWt = NULL;
	double* pWtOpt = NULL;
	if (nWeighted)
	{
		pWt = vWtBasic;
		pWtOpt = vWtOpt;
	}

	int nN = 0, nMissing = 0;
	double mean, sd, sem, variance, sum, skew, kurt, uss, css, cov, mad, wsum, gmean;
	mean = sd = sem = variance = sum = skew = kurt = uss = css = cov = mad = wsum = gmean = NANUM;
	int rc = ocmath_basic_summary_stats(nSize, vData, &nN, &mean, &sd, &sem, &variance, &sum, &skew, &kurt, &uss, &css,
		&cov, &mad, &nMissing, &wsum, &gmean, nDiv, pWt);

	double mode, gsd, lcl, ucl, sd2, sd3;
	mode = gsd = lcl = ucl = sd2 = sd3 = NANUM;
	bool bMulti = false;
	int rc2 = ocmath_opt_summary_stats(nSize, vData, 0.95, &mode, &bMulti, &gsd, &lcl, &ucl, &sd2, &sd3, nDiv, pWtOpt);

	vector vOut;
	vOut.Add(nN);
	vOut.Add(nMissing);
	vOut.Add(mean);
	vOut.Add(sd);
	vOut.Add(sem);
	vOut.Add(variance);
	vOut.Add(sum);
	vOut.Add(skew);
	vOut.Add(kurt);
	vOut.Add(uss);
	vOut.Add(css);
	vOut.Add(cov);
	vOut.Add(mad);
	vOut.Add(wsum);
	vOut.Add(gmean);
	vOut.Add(gsd);
	vOut.Add(mode);
	vOut.Add(lcl);
	vOut.Add(ucl);
	vOut.Add(sd2);
	vOut.Add(sd3);
	if (rc3 != 0)
		vQ = NANUM;
	for (int jj = 0; jj < vQ.GetSize(); jj++)
		vOut.Add(vQ[jj]);

	Worksheet wksOut = result_sheet(strBook);
	Dataset ds(wksOut, 0);
	ds = vOut;
	return 100 * rc + 10 * rc2 + rc3;
}

// Every column of sheet 1 is one input of Statistics on Rows. Sheet R gets one column per quantity.
int argos_rows(string strBook, int nDiv)
{
	Worksheet wks(strBook);
	int nCols = wks.GetNumCols();
	int nRows = wks.GetNumRows();
	matrix m(nRows, nCols);
	m = NANUM;
	for (int ic = 0; ic < nCols; ic++)
	{
		Dataset dsCol(wks, ic);
		vector v;
		v = dsCol;
		for (int ir = 0; ir < v.GetSize() && ir < nRows; ir++)
			m[ir][ic] = v[ir];
	}
	vector mean(nRows), sd(nRows), sem(nRows), vmin(nRows), vmax(nRows), sum(nRows), n(nRows), lcl(nRows), ucl(nRows),
		variance(nRows), skew(nRows), kurt(nRows), uss(nRows), css(nRows), cov(nRows), mad(nRows), gmean(nRows),
		mode(nRows), gsd(nRows), sd2(nRows), sd3(nRows);
	vector<int> missing(nRows);
	bool bMulti = false;
	int rc = ocmath_row_desc_stats_ex(nRows, nCols, m, mean, sd, sem, vmin, vmax, sum, n, lcl, ucl, variance, skew, kurt,
		uss, css, cov, mad, missing, gmean, mode, &bMulti, gsd, sd2, sd3, nDiv);

	Worksheet wksOut = result_sheet(strBook);
	while (wksOut.GetNumCols() < 21)
		wksOut.AddCol();
	vector vMissing;
	vMissing = missing;
	Dataset d0(wksOut, 0); d0 = n;
	Dataset d1(wksOut, 1); d1 = vMissing;
	Dataset d2(wksOut, 2); d2 = mean;
	Dataset d3(wksOut, 3); d3 = sd;
	Dataset d4(wksOut, 4); d4 = sem;
	Dataset d5(wksOut, 5); d5 = variance;
	Dataset d6(wksOut, 6); d6 = sum;
	Dataset d7(wksOut, 7); d7 = skew;
	Dataset d8(wksOut, 8); d8 = kurt;
	Dataset d9(wksOut, 9); d9 = uss;
	Dataset d10(wksOut, 10); d10 = css;
	Dataset d11(wksOut, 11); d11 = cov;
	Dataset d12(wksOut, 12); d12 = mad;
	Dataset d13(wksOut, 13); d13 = gmean;
	Dataset d14(wksOut, 14); d14 = gsd;
	Dataset d15(wksOut, 15); d15 = mode;
	Dataset d16(wksOut, 16); d16 = sd2;
	Dataset d17(wksOut, 17); d17 = sd3;
	Dataset d18(wksOut, 18); d18 = vmin;
	Dataset d19(wksOut, 19); d19 = vmax;
	return rc;
}
