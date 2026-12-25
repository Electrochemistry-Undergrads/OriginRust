// Our own Origin C helper for the repeated measures ANOVA reference runs (suite rmdunnett). The X-Functions
// ANOVAOneWayRM and ANOVATwoWayRM take no script arguments, so the helper makes their operation with Origin's
// public op_create, fills the same settings tree the dialog fills, calculates, and writes the Dunnett, the other
// means comparisons and the descriptive numbers into a new sheet "R" of the case's book. No window is opened.
// Nothing here is copied from OriginLab code.
//
// Input (sheet 1 of the book): column A the subjects, B the factor levels (text), C the data; for two factors
// column A subjects, B factor A, C factor B, D the data.
// Output (sheet "R"): column 1 a tag, columns 2 to 11 numbers. The tag "info" row holds: calculation code (0 is
// success, -1 where Origin refuses the data).
#include <Origin.h>
#include <Operation.h>

static void put_row(Worksheet& wks, int nRow, LPCSTR lpcszTag, const vector& v)
{
	while (wks.GetNumCols() < 1 + v.GetSize())
		wks.AddCol();
	if (wks.GetNumRows() <= nRow)
		wks.SetSize(nRow + 1, -1);
	wks.SetCell(nRow, 0, lpcszTag);
	for (int ii = 0; ii < v.GetSize(); ii++)
	{
		Dataset ds(wks, ii + 1);
		if (ds.GetSize() <= nRow)
			ds.SetSize(nRow + 1);
		ds[nRow] = v[ii];
	}
}

static Worksheet add_result_sheet(Worksheet& wks)
{
	WorksheetPage pg = wks.GetPage();
	Layer lyOld = pg.Layers("R");
	if (lyOld)
		lyOld.Destroy();
	int nIndex = pg.AddLayer("R");
	Worksheet wksOut = pg.Layers(nIndex);
	return wksOut;
}

static void set_check(TreeNode& tr, LPCSTR lpcszName, int nValue)
{
	TreeNode n = tr.GetNode(lpcszName);
	if (n)
		n.nVal = nValue;
}

// Writes every row of every means comparison table below trMC, tagged with the table's node name.
static void put_comparisons(Worksheet& wksOut, int& nRow, TreeNode& trMC)
{
	foreach (TreeNode trTable in trMC.Children)
	{
		foreach (TreeNode trRow in trTable.Children)
		{
			vector v;
			foreach (TreeNode trCell in trRow.Children)
				v.Add(trCell.dVal);
			if (v.GetSize() > 1)
				put_row(wksOut, nRow++, trTable.tagName, v);
		}
	}
}

// nMask: 1 Tukey, 2 Bonferroni, 4 Dunn-Sidak, 8 Fisher LSD, 16 Scheffe, 32 Dunnett, 64 Holm-Bonferroni, 128 Holm-Sidak.
int argos_rm1(string strBook, double dAlpha, int nCtrl, int nMask)
{
	Worksheet wks(strBook);
	bool bOK = false;
	Operation& op = (Operation&)op_create("ANOVAOneWayRM", bOK, 0);
	if (!bOK)
		return -1;
	Tree trOp;
	op.GetTree(trOp);
	Tree trGUI;
	TreeNode trOutGUI = trGUI.AddNode("GUI");
	trOutGUI.Replace(trOp.GUI.Clone());
	op.OnInitOperationTreeFromOCLT(trOp, trGUI);
	op.SetTree(trOp);
	op.GetTree(trOp);

	DataRange dr;
	dr.Create();
	dr.Add("Factor", wks, 0, 1, -1, 1);
	dr.Add("Data", wks, 0, 2, -1, 2);
	dr.Add("Subject", wks, 0, 0, -1, 0);
	TreeNode trIn = trOp.GUI.InputData;
	dr.GetTree(trIn, DRTREE_ANOVA_ONE_WAY_INDEXED);

	trOp.GUI.alpha.dVal = dAlpha;
	trOp.GUI.MeansComp.SigLevel.dVal = dAlpha;
	TreeNode trMeans = trOp.GUI.MeansComp;
	set_check(trMeans, "Tukey", (nMask & 1) ? 1 : 0);
	set_check(trMeans, "Bonferroni", (nMask & 2) ? 1 : 0);
	set_check(trMeans, "DunnSidak", (nMask & 4) ? 1 : 0);
	set_check(trMeans, "FisherLSD", (nMask & 8) ? 1 : 0);
	set_check(trMeans, "Scheffe", (nMask & 16) ? 1 : 0);
	set_check(trMeans, "HolmBonf", (nMask & 64) ? 1 : 0);
	set_check(trMeans, "HolmSidak", (nMask & 128) ? 1 : 0);
	trOp.GUI.MeansComp.Dunnett.Use = (nMask & 32) ? 1 : 0;
	trOp.GUI.MeansComp.Dunnett.CtrlLevel1.nVal = nCtrl;
	op.SetTree(trOp);
	int nAutoUpdate = 0;
	op.OnNoEdit(0, nAutoUpdate);
	int nCalc = op.Calculate();
	op.GetTree(trOp);

	Worksheet wksOut = add_result_sheet(wks);
	int nRow = 0;
	TreeNode trCalc = trOp.Calculation;
	vector vInfo;
	vInfo.Add(nCalc);
	put_row(wksOut, nRow++, "info", vInfo);
	TreeNode trMC = trCalc.MeansComp;
	put_comparisons(wksOut, nRow, trMC);
	TreeNode trWS = trCalc.ANOVAWS;
	foreach (TreeNode trRow in trWS.Children)
	{
		vector v;
		foreach (TreeNode trCell in trRow.Children)
			v.Add(trCell.dVal);
		if (v.GetSize() > 0)
			put_row(wksOut, nRow++, "ws", v);
	}
	op.DestroyInternal();
	return nCalc;
}

// The two-factor design: columns A subjects, B factor A, C factor B, D data; nMask as for argos_rm1, nCtrlA and nCtrlB
// the control levels of Dunnett's test. The sheet holds the "info" row, then the comparison rows of the two main effects.
int argos_rm2(string strBook, double dAlpha, int nCtrlA, int nCtrlB, int nMask, int nInteract)
{
	Worksheet wks(strBook);
	bool bOK = false;
	Operation& op = (Operation&)op_create("ANOVATwoWayRM", bOK, 0);
	if (!bOK)
		return -1;
	Tree trOp;
	op.GetTree(trOp);
	Tree trGUI;
	TreeNode trOutGUI = trGUI.AddNode("GUI");
	trOutGUI.Replace(trOp.GUI.Clone());
	op.OnInitOperationTreeFromOCLT(trOp, trGUI);
	op.SetTree(trOp);
	op.GetTree(trOp);

	DataRange dr;
	dr.Create();
	dr.Add("Factor0", wks, 0, 1, -1, 1);
	dr.Add("Factor1", wks, 0, 2, -1, 2);
	dr.Add("Data", wks, 0, 3, -1, 3);
	dr.Add("Subject", wks, 0, 0, -1, 0);
	TreeNode trIn = trOp.GUI.InputData;
	dr.GetTree(trIn, DRTREE_ANOVA_TWO_WAY_INDEXED);

	trOp.GUI.alpha.dVal = dAlpha;
	trOp.GUI.Interactions.nVal = nInteract;
	trOp.GUI.MeansComp.SigLevel.dVal = dAlpha;
	TreeNode trMeans = trOp.GUI.MeansComp;
	set_check(trMeans, "Tukey", (nMask & 1) ? 1 : 0);
	set_check(trMeans, "Bonferroni", (nMask & 2) ? 1 : 0);
	set_check(trMeans, "DunnSidak", (nMask & 4) ? 1 : 0);
	set_check(trMeans, "FisherLSD", (nMask & 8) ? 1 : 0);
	set_check(trMeans, "Scheffe", (nMask & 16) ? 1 : 0);
	set_check(trMeans, "HolmBonf", (nMask & 64) ? 1 : 0);
	set_check(trMeans, "HolmSidak", (nMask & 128) ? 1 : 0);
	trOp.GUI.MeansComp.Dunnett.Use = (nMask & 32) ? 1 : 0;
	trOp.GUI.MeansComp.Dunnett.CtrlLevel1.nVal = nCtrlA;
	trOp.GUI.MeansComp.Dunnett.CtrlLevel2.nVal = nCtrlB;
	op.SetTree(trOp);
	int nAutoUpdate = 0;
	op.OnNoEdit(0, nAutoUpdate);
	int nCalc = op.Calculate();
	op.GetTree(trOp);

	Worksheet wksOut = add_result_sheet(wks);
	int nRow = 0;
	vector vInfo;
	vInfo.Add(nCalc);
	put_row(wksOut, nRow++, "info", vInfo);
	// One block per effect, each after a row with the effect's name.
	TreeNode trA = trOp.Calculation.FactorA.MeansComp;
	TreeNode trB = trOp.Calculation.FactorB.MeansComp;
	put_row(wksOut, nRow++, "FactorA", vInfo);
	put_comparisons(wksOut, nRow, trA);
	put_row(wksOut, nRow++, "FactorB", vInfo);
	put_comparisons(wksOut, nRow, trB);
	op.DestroyInternal();
	return nCalc;
}
