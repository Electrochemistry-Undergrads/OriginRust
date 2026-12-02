"""Reference values for crates/calc/src/western.rs (T584): Western blot band quantification.

Per lane: (target - background) / (loading - background); fold change against the control group's mean ratio; per
group the mean, SD and SEM of the fold change, its t interval and Welch's test against the control (scipy).
Run: python3 tools/western-ref.py (prints the numbers pasted into the calc test).
"""
import numpy as np
from scipy import stats

groups = ["ctrl"] * 3 + ["drug"] * 4 + ["dose2"] * 3
target = np.array([1200.0, 1350.0, 1100.0, 2600.0, 2900.0, 2400.0, 2750.0, 800.0, 950.0, 700.0])
loading = np.array([5000.0, 5200.0, 4800.0, 5100.0, 4900.0, 5000.0, 5300.0, 5000.0, 5100.0, 4950.0])
bg = 100.0
ratio = (target - bg) / (loading - bg)
g = np.array(groups)
mc = ratio[g == "ctrl"].mean()
fold = ratio / mc
for name in ["ctrl", "drug", "dose2"]:
    f = fold[g == name]
    r = ratio[g == name]
    n = len(f)
    sd = f.std(ddof=1)
    sem = sd / np.sqrt(n)
    t = stats.t.ppf(0.975, n - 1)
    p = np.nan if name == "ctrl" else stats.ttest_ind(f, fold[g == "ctrl"], equal_var=False).pvalue
    print(f"{name}: n={n} mean_ratio={r.mean():.15g} sd_ratio={r.std(ddof=1):.15g} mean_fold={f.mean():.15g} "
          f"sd_fold={sd:.15g} sem={sem:.15g} low={f.mean() - t * sem:.15g} high={f.mean() + t * sem:.15g} p={p:.15g}")
print("fold", ", ".join(f"{v:.15g}" for v in fold))

# T593: one-way ANOVA of the fold changes and Dunnett's many-to-one test against the control.
ctrl, drug, dose2 = (fold[g == n] for n in ["ctrl", "drug", "dose2"])
a = stats.f_oneway(ctrl, drug, dose2)
print(f"anova F={a.statistic:.15g} p={a.pvalue:.15g}")
d = stats.dunnett(drug, dose2, control=ctrl)
print("dunnett t", ", ".join(f"{v:.15g}" for v in d.statistic), "p", ", ".join(f"{v:.15g}" for v in d.pvalue))

# T620: Tukey-Kramer all-pairs comparisons of the fold changes (scipy.stats.tukey_hsd).
t = stats.tukey_hsd(ctrl, drug, dose2)
ci = t.confidence_interval(0.95)
for i, j in [(0, 1), (0, 2), (1, 2)]:
    print(f"tukey {i}-{j}: diff={t.statistic[i, j]:.15g} p={t.pvalue[i, j]:.15g} low={ci.low[i, j]:.15g} high={ci.high[i, j]:.15g}")

# T621: the same on log2 fold changes (fold = ratio / geometric mean of the control's ratios).
gm = np.exp(np.log(ratio[g == "ctrl"]).mean())
y = np.log2(ratio / gm)
yc, yd, ye = (y[g == n] for n in ["ctrl", "drug", "dose2"])
for name, v in [("ctrl", yc), ("drug", yd), ("dose2", ye)]:
    n = len(v); sem = v.std(ddof=1) / np.sqrt(n); tq = stats.t.ppf(0.975, n - 1)
    p = np.nan if name == "ctrl" else stats.ttest_ind(v, yc, equal_var=False).pvalue
    print(f"log2 {name}: gmean={2 ** v.mean():.15g} sd={v.std(ddof=1):.15g} low={2 ** (v.mean() - tq * sem):.15g} high={2 ** (v.mean() + tq * sem):.15g} p={p:.15g}")
a = stats.f_oneway(yc, yd, ye)
print(f"log2 anova F={a.statistic:.15g} p={a.pvalue:.15g}")
t = stats.tukey_hsd(yc, yd, ye)
ci = t.confidence_interval(0.95)
for i, j in [(0, 1), (0, 2), (1, 2)]:
    print(f"log2 tukey {i}-{j}: ratio={2 ** t.statistic[i, j]:.15g} p={t.pvalue[i, j]:.15g} low={2 ** ci.low[i, j]:.15g} high={2 ** ci.high[i, j]:.15g}")
