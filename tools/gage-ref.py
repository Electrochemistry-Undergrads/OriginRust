#!/usr/bin/env python3
"""Reference values of the gage studies (T795), computed without Argos.

Writes our own synthetic data (seeded, balanced) as CSV files into crates/calc/tests/data/gage/ and the reference numbers
into crates/calc/tests/data/gage/reference.txt (one `key value` per line). The numbers come from statsmodels (anova_lm for
the ANOVA tables, OLS for the linearity regression), from scipy (the t and F tails, and the range constants by numerical
integration with scipy.integrate.quad) and from the component formulas of OriginLab's "Algorithm for Gage Study" written
out here again. Argos's own numerics are not used for any number.

Run:  <python with statsmodels and scipy> -I tools/gage-ref.py
"""

import math
import os
import sys

import numpy as np
import pandas as pd
import statsmodels.formula.api as smf
from statsmodels.stats.anova import anova_lm
from scipy import integrate, stats

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), ".."))
OUT = os.path.join(ROOT, "crates", "calc", "tests", "data", "gage")
ALPHA = 0.05
K_STUDY = 6.0


def range_constants(m):
    """d2(m) and d3(m) of the range of m standard normals, by quad over the density of the range."""
    def pdf_w(w):
        # density of the range of m normals: m (m-1) \int phi(x) phi(x+w) (Phi(x+w)-Phi(x))^(m-2) dx
        f = lambda x: stats.norm.pdf(x) * stats.norm.pdf(x + w) * (stats.norm.cdf(x + w) - stats.norm.cdf(x)) ** (m - 2)
        return m * (m - 1) * integrate.quad(f, -12, 12, limit=400)[0]
    d2 = integrate.quad(lambda w: w * pdf_w(w), 0, 30, limit=400)[0]
    e2 = integrate.quad(lambda w: w * w * pdf_w(w), 0, 30, limit=400)[0]
    return d2, math.sqrt(e2 - d2 * d2)


def d2_star(m, g):
    d2, d3 = range_constants(m)
    return math.sqrt(d2 * d2 + d3 * d3 / g)


def crossed_data(seed, r, s, t, part_sd, op_sd, inter_sd, err_sd):
    rng = np.random.RandomState(seed)
    pe = rng.normal(0, part_sd, r)
    oe = rng.normal(0, op_sd, s)
    ie = rng.normal(0, inter_sd, (r, s))
    rows = []
    for i in range(r):
        for j in range(s):
            for k in range(t):
                rows.append((i + 1, j + 1, round(50.0 + pe[i] + oe[j] + ie[i, j] + rng.normal(0, err_sd), 4)))
    return pd.DataFrame(rows, columns=["part", "operator", "value"])


def nested_data(seed, s, r, t, part_sd, op_sd, err_sd):
    rng = np.random.RandomState(seed)
    oe = rng.normal(0, op_sd, s)
    rows = []
    pid = 0
    for j in range(s):
        for i in range(r):
            pid += 1
            pe = rng.normal(0, part_sd)
            for k in range(t):
                rows.append((pid, j + 1, round(50.0 + oe[j] + pe + rng.normal(0, err_sd), 4)))
    return pd.DataFrame(rows, columns=["part", "operator", "value"])


def crossed_reference(df, prefix, out, tol):
    r = df.part.nunique()
    s = df.operator.nunique()
    t = len(df) // (r * s)
    full = smf.ols("value ~ C(part) + C(operator) + C(part):C(operator)", data=df).fit()
    a_full = anova_lm(full, typ=1)
    ms = {}
    ss_part = a_full.loc["C(part)", "sum_sq"]
    ss_op = a_full.loc["C(operator)", "sum_sq"]
    ss_pair = a_full.loc["C(part):C(operator)", "sum_sq"]
    ss_rep = a_full.loc["Residual", "sum_sq"]
    df_part, df_op, df_pair, df_rep = r - 1, s - 1, (r - 1) * (s - 1), r * s * (t - 1)
    p_pair = a_full.loc["C(part):C(operator)", "PR(>F)"]
    out[f"{prefix}.ss_part"] = ss_part
    out[f"{prefix}.ss_operator"] = ss_op
    out[f"{prefix}.ss_part_operator"] = ss_pair
    out[f"{prefix}.ss_repeatability"] = ss_rep
    out[f"{prefix}.p_part_operator"] = p_pair
    out[f"{prefix}.f_part_operator"] = a_full.loc["C(part):C(operator)", "F"]
    # The published algorithm tests Part and Operator against the Part*Operator mean square (not the residual).
    ms_pair_full = ss_pair / df_pair
    out[f"{prefix}.p_part"] = stats.f.sf((ss_part / df_part) / ms_pair_full, df_part, df_pair)
    out[f"{prefix}.p_operator"] = stats.f.sf((ss_op / df_op) / ms_pair_full, df_op, df_pair)
    keep = not (p_pair >= ALPHA)
    if keep:
        ms_rep = ss_rep / df_rep
        ms_pair = ss_pair / df_pair
        ms_op = ss_op / (s - 1)
        ms_part = ss_part / (r - 1)
        vc_rep = ms_rep
        # Each component is set to 0 when negative (the published rule), before the sums.
        vc_op = max((ms_op - ms_pair) / (r * t), 0.0)
        vc_pair = max((ms_pair - ms_rep) / t, 0.0)
        vc_part = (ms_part - ms_pair) / (s * t)
        vc_repro = vc_op + vc_pair
    else:
        ss_r = ss_rep + ss_pair
        df_r = df_rep + df_pair
        ms_r = ss_r / df_r
        ms_op = ss_op / (s - 1)
        ms_part = ss_part / (r - 1)
        vc_rep = ms_r
        vc_op = max((ms_op - ms_r) / (r * t), 0.0)
        vc_pair = 0.0
        vc_part = (ms_part - ms_r) / (s * t)
        vc_repro = vc_op
        out[f"{prefix}.f_part_reduced"] = (ms_part / ms_r)
        out[f"{prefix}.f_operator_reduced"] = (ms_op / ms_r)
    vc_gage = max(vc_rep, 0) + max(vc_repro, 0)  # vc_repro already has its parts clipped
    vc_part = max(vc_part, 0)
    vc_total = vc_gage + vc_part
    sd = {k: math.sqrt(max(v, 0)) for k, v in {"gage": vc_gage, "rep": vc_rep, "repro": vc_repro, "part": vc_part, "total": vc_total}.items()}
    out[f"{prefix}.interaction_kept"] = 1 if keep else 0
    out[f"{prefix}.varcomp.total_gage"] = vc_gage
    out[f"{prefix}.varcomp.repeatability"] = vc_rep
    out[f"{prefix}.varcomp.reproducibility"] = vc_repro
    out[f"{prefix}.varcomp.part"] = vc_part
    out[f"{prefix}.varcomp.total"] = vc_total
    out[f"{prefix}.stddev.total_gage"] = sd["gage"]
    out[f"{prefix}.study_var.total_gage"] = K_STUDY * sd["gage"]
    out[f"{prefix}.study_pct.total_gage"] = 100 * K_STUDY * sd["gage"] / (K_STUDY * sd["total"])
    out[f"{prefix}.pct_tolerance.total_gage"] = 100 * K_STUDY * sd["gage"] / tol
    out[f"{prefix}.contribution.total_gage"] = 100 * vc_gage / vc_total
    out[f"{prefix}.ndc"] = math.floor(1.41 * sd["part"] / sd["gage"])


def xbar_r_reference(df, prefix, out, tol):
    r = df.part.nunique()
    s = df.operator.nunique()
    t = len(df) // (r * s)
    cell = df.groupby(["part", "operator"]).value
    rbar = (cell.max() - cell.min()).mean()
    d2_rep = d2_star(t, r * s)
    sd_rep = rbar / d2_rep
    opm = df.groupby("operator").value.mean()
    d2_op = d2_star(s, 1)
    repro_sq = max(((opm.max() - opm.min()) / d2_op) ** 2 - sd_rep ** 2 / (r * t), 0.0)
    pm = df.groupby("part").value.mean()
    d2_part = d2_star(r, 1)
    sd_part = (pm.max() - pm.min()) / d2_part
    vc_gage = sd_rep ** 2 + repro_sq
    vc_total = vc_gage + sd_part ** 2
    out[f"{prefix}.xbar_r.sd_repeatability"] = sd_rep
    out[f"{prefix}.xbar_r.sd_reproducibility"] = math.sqrt(repro_sq)
    out[f"{prefix}.xbar_r.sd_part"] = sd_part
    out[f"{prefix}.xbar_r.study_var.total_gage"] = K_STUDY * math.sqrt(vc_gage)
    out[f"{prefix}.xbar_r.study_pct.total_gage"] = 100 * math.sqrt(vc_gage) / math.sqrt(vc_total)
    out[f"{prefix}.xbar_r.pct_tolerance.total_gage"] = 100 * K_STUDY * math.sqrt(vc_gage) / tol
    out[f"{prefix}.xbar_r.d2_star_repeatability"] = d2_rep


def nested_reference(df, prefix, out):
    s = df.operator.nunique()
    r = df.groupby("operator").part.nunique().iloc[0]
    t = len(df) // df.part.nunique()
    # Parts are nested in operators, so the design of operator + part is rank-deficient. The between-part sum of squares
    # of the one-way model over parts equals SS(operator) + SS(part(operator)) in a balanced nested design, and its
    # residual is the repeatability.
    one_way_part = anova_lm(smf.ols("value ~ C(part)", data=df).fit(), typ=1)
    one_way_op = anova_lm(smf.ols("value ~ C(operator)", data=df).fit(), typ=1)
    ss_op = one_way_op.loc["C(operator)", "sum_sq"]
    ss_po = one_way_part.loc["C(part)", "sum_sq"] - ss_op
    ss_rep = one_way_part.loc["Residual", "sum_sq"]
    df_op, df_po, df_rep = s - 1, (r - 1) * s, s * r * (t - 1)
    ms_op, ms_po, ms_rep = ss_op / df_op, ss_po / df_po, ss_rep / df_rep
    vc_rep = ms_rep
    vc_repro = max((ms_op - ms_po) / (r * t), 0)
    vc_part = max((ms_po - ms_rep) / t, 0)
    vc_gage = vc_rep + vc_repro
    vc_total = vc_gage + vc_part
    out[f"{prefix}.ss_operator"] = ss_op
    out[f"{prefix}.ss_part_operator"] = ss_po
    out[f"{prefix}.ss_repeatability"] = ss_rep
    out[f"{prefix}.p_operator"] = stats.f.sf(ms_op / ms_po, df_op, df_po)
    out[f"{prefix}.varcomp.total_gage"] = vc_gage
    out[f"{prefix}.varcomp.part"] = vc_part
    out[f"{prefix}.varcomp.total"] = vc_total
    out[f"{prefix}.contribution.total_gage"] = 100 * vc_gage / vc_total
    out[f"{prefix}.study_var.total_gage"] = K_STUDY * math.sqrt(vc_gage)


def type1_reference(values, reference, tol, out):
    n = len(values)
    mean = float(np.mean(values))
    sd = float(np.std(values, ddof=1))
    sv = K_STUDY * sd
    bias = mean - reference
    t = math.sqrt(n) * abs(bias) / sd
    p = 2 * stats.t.sf(t, n - 1)
    k = 20.0
    cg = (k / 100 * tol) / sv
    cgk = ((k / 200) * tol - abs(bias)) / (sv / 2)
    out["type1.n"] = n
    out["type1.mean"] = mean
    out["type1.sd"] = sd
    out["type1.bias"] = bias
    out["type1.t"] = t
    out["type1.p"] = p
    out["type1.cg"] = cg
    out["type1.cgk"] = cgk
    out["type1.pct_var_repeatability"] = sv / tol * 100
    out["type1.pct_var_bias"] = (k * sv / 2) / ((k / 200) * tol - abs(bias))


def linearity_reference(df, out):
    m = smf.ols("bias ~ reference", data=df).fit()
    out["lin.slope"] = m.params["reference"]
    out["lin.intercept"] = m.params["Intercept"]
    out["lin.slope_se"] = m.bse["reference"]
    out["lin.slope_p"] = m.pvalues["reference"]
    out["lin.s"] = math.sqrt(m.mse_resid)
    out["lin.r_squared"] = m.rsquared
    out["lin.n"] = int(m.nobs)
    pv = 0.083
    out["lin.linearity_pv083"] = abs(m.params["reference"]) * pv
    out["lin.pct_linearity"] = abs(m.params["reference"]) * 100
    per = df.groupby("reference").bias.mean()
    out["lin.average_bias"] = df.bias.mean()
    out["lin.bias_first_ref"] = per.iloc[0]


def main():
    os.makedirs(OUT, exist_ok=True)
    out = {}
    tol = 20.0
    # Crossed without a significant interaction, and with one.
    a = crossed_data(795, 10, 3, 3, part_sd=3.0, op_sd=0.5, inter_sd=0.0, err_sd=0.8)
    b = crossed_data(796, 6, 3, 3, part_sd=2.0, op_sd=0.4, inter_sd=1.5, err_sd=0.4)
    a.to_csv(os.path.join(OUT, "crossed_noint.csv"), index=False)
    b.to_csv(os.path.join(OUT, "crossed_int.csv"), index=False)
    crossed_reference(a, "crossed_noint", out, tol)
    crossed_reference(b, "crossed_int", out, tol)
    xbar_r_reference(a, "crossed_noint", out, tol)
    xbar_r_reference(b, "crossed_int", out, tol)
    n = nested_data(797, 3, 5, 3, part_sd=2.0, op_sd=0.6, err_sd=0.5)
    n.to_csv(os.path.join(OUT, "nested.csv"), index=False)
    nested_reference(n, "nested", out)
    rng = np.random.RandomState(798)
    vals = np.round(5.0 + 0.0005 + rng.normal(0, 0.0033, 50), 6)
    pd.DataFrame({"value": vals}).to_csv(os.path.join(OUT, "type1.csv"), index=False)
    type1_reference(vals, 5.0, 0.1, out)
    lin_rows = []
    rng = np.random.RandomState(799)
    refs = [2.0, 5.0, 9.0, 14.0, 20.0, 26.0, 30.0, 35.0, 40.0, 45.0]
    for i, ref in enumerate(refs):
        for k in range(5):
            # bias = 0.2 + 0.02 * (reference - 20) + noise: a slope near the tutorial's 0.018, with a clear linearity.
            y = ref + 0.2 + 0.02 * (ref - 20) + rng.normal(0, 0.15)
            lin_rows.append((i + 1, ref, round(y, 4)))
    ldf = pd.DataFrame(lin_rows, columns=["part", "reference", "value"])
    ldf["bias"] = ldf.value - ldf.reference
    ldf[["part", "reference", "value"]].to_csv(os.path.join(OUT, "linearity.csv"), index=False)
    linearity_reference(ldf, out)
    for m in (12, 30):
        d2, d3 = range_constants(m)
        out[f"range.d2.{m}"] = d2
        out[f"range.d3.{m}"] = d3
    with open(os.path.join(OUT, "reference.txt"), "w") as fh:
        fh.write("# Reference values of tools/gage-ref.py (statsmodels, scipy, the component formulas of the published page).\n")
        for key in sorted(out):
            v = out[key]
            fh.write(f"{key} {float(v):.12g}\n")
    print(f"wrote {len(out)} reference values to {OUT}")


if __name__ == "__main__":
    sys.exit(main())
