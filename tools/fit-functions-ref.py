"""Reference values for the fit functions of T780 (crates/fit/tests/it/documented_functions.rs).

Usage: python tools/fit-functions-ref.py > crates/fit/tests/data/documented_functions.json

Every function is written here from the text of its page in OriginLab's fitting function reference
(docs.originlab.com/origin-help/<name>-fitfunc/), in the page's own form and parameter order, and evaluated with mpmath
at 60 digits. Nothing is taken from Argos's own formulas. The corrections of the published text are marked with
"corrected" and explained in docs/spec/fit-function-catalog.md. The parameter values are those printed on the sample
curves (where they show something), and the same times a factor per parameter, so that no two parameters are equal.
"""

import inspect
import json

import mpmath as mp

mp.mp.dps = 60
exp, ln, sqrt, pi = mp.exp, mp.log, mp.sqrt, mp.pi
log10 = mp.log10
ten = lambda u: mp.mpf(10) ** u  # noqa: E731
NANO = mp.mpf(10) ** -9


def tight(v0, e, i, k):
    return v0 / (2 * e) * (e - i - k + sqrt((e - i - k) ** 2 + 4 * e * k))


def quadratic(a, b, c):
    return (-b + sqrt(b * b - 4 * a * c)) / (2 * a)


def logistic(low, high, exponent):
    return low + (high - low) / (ten(exponent) + 1)


def hill(low, high, k, x, s):
    return low if x == 0 else low + (high - low) / (1 + (k / x) ** s)


def competitive_binding(x, K1, L, K2, K3, I, K4, Bmax):
    KA = K2 + K1 * L * NANO
    KB = K4 + K3 * I * NANO
    S = sqrt(4 * NANO**2 * K1 * K3 * L * I + (KA - KB) ** 2)
    KF, KS = (KA + KB + S) / 2, (KA + KB - S) / 2
    Q = K1 * L * Bmax / (KF - KS) * NANO
    return Q * (K4 * (KF - KS) / (KF * KS) + (K4 - KF) * exp(-KF * x) / KF - (K4 - KS) * exp(-KS * x) / KS)


def assoc(x, L, Kon, Koff, Bmax):
    return L * Bmax / (L + Koff / Kon) * (1 - exp(-(L * Kon + Koff) * x))


def ligand_depletion(x, logKi, Bmax, NS, Hot, KdNM, SpAct, Vol):
    R = NS + 1
    KdCPM = 1000 * SpAct * Vol * KdNM
    S = Hot + KdCPM * (ten(x - logKi) + 1)
    return quadratic(-R, Bmax + NS * Hot + R * S, -Hot * (Bmax + S * NS))


def total_depletion(x, V, SA, KdnM, NS, Bmax):
    K = 1000 * V * KdnM * SA
    return quadratic(-NS - 1, K + Bmax + NS * K + x + 2 * NS * x, -x * (Bmax + NS * K + NS * x))


def allosteric_modulator(x, logKb, logAlpha, y0, RadioligandNM, HotKdNM):
    ratio = ten(x + 9) / ten(logKb + 9)
    apparent = HotKdNM * (ratio + 1) / (ten(logAlpha) * ratio + 1)
    return y0 * (RadioligandNM / (RadioligandNM + apparent)) / (RadioligandNM / (RadioligandNM + HotKdNM))


def thermal(x, ri, rs, li, ls, Tm, dh, dcp):
    dG = dh * (Tm - x) / (Tm + 273) - dcp * (Tm - x) + (x + 273) * dcp * ln((Tm + 273) / (x + 273))
    K = exp(-dG / (mp.mpf("1.98") * (x + 273)))  # corrected: the page has no minus sign
    return K / (1 + K) * (ri + rs * x - li - ls * x) + li + ls * x


def chemical(x, ui, us, li, ls, m, g):
    K = exp((m * x + g) / (mp.mpf("1.98") * 298))  # the page gives no value for T
    return K / (1 + K) * (ui + us * x - li - ls * x) + li + ls * x


def giddings(x, y0, xc, w, A):
    if x <= 0:
        return y0 + (A * xc / w**2 * exp(-xc / w) if x == 0 else 0)
    return y0 + A / w * sqrt(xc / x) * mp.besseli(1, 2 * sqrt(xc * x) / w) * exp(-(x + xc) / w)


def pearson_iv(x, y0, A, m, v, alpha, lam):
    t = (x - lam) / alpha
    k = 2 ** (2 * m - 2) * abs(mp.gamma(mp.mpc(m, v / 2))) ** 2 / (pi * alpha * mp.gamma(2 * m - 1))
    return y0 + A * k * (1 + t * t) ** (-m) * exp(-v * mp.atan(t))  # corrected: the page does not square t


def fraser_suzuki(x, y0, xc, A, w, a3):
    u = 1 + 2 * a3 * (x - xc) / w
    return y0 if u <= 0 else y0 + A * exp(-ln(2) * (ln(u) / a3) ** 2)


def grow3dec2(x, y0, xc, Ag1, tg1, Ag2, tg2, Ag3, tg3, Ad1, td1, Ad2, td2):
    if x <= xc:
        grow = ((Ag1, tg1), (Ag2, tg2), (Ag3, tg3))
        return y0 + Ad1 + Ad2 + sum(a * (exp(-xc / t) - exp(-x / t)) for a, t in grow)
    return y0 + Ad1 * exp(-(x - xc) / td1) + Ad2 * exp(-(x - xc) / td2)


def two_site_ki(x, A1, A2, logKi_1, logKi_2, fraction, H1, H2_1, H2_2):
    x1, x2 = log10(ten(logKi_1) * (1 + H1 / H2_1)), log10(ten(logKi_2) * (1 + H1 / H2_2))
    return A2 + (A1 - A2) * fraction / (1 + ten(x - x1)) + (A1 - A2) * (1 - fraction) / (1 + ten(x - x2))


def up(x, start, a, tau):
    return 0 if x < start else a * (1 - exp(-(x - start) / tau))


EK, DR, BI, EX = "Enzyme Kinetics 2", "Dose Response", "Binding", "Exponential"
# name: (category, function, sample parameters, x values from, to)
FUNCTIONS = {
    "AbsoluteIC50": (DR, lambda x, B, Bt, Tp, AbsIC50, s: (lambda fifty: Bt + (Tp - Bt) / (1 + ((Tp - Bt) / (fifty - Bt) - 1) * (AbsIC50 / x) ** s))((Tp + B) / 2), (100, 1300, 3500, 0.1, -1), 0.001, 10),
    "AllostericModulator": (BI, allosteric_modulator, (-7.5, -0.6, 1800, 1, 1), -11, -4),
    "AllostericShift": (DR, lambda x, B, KB, alpha, Bt, Tp, EC50, s: hill(Bt, Tp, EC50 * (B + KB) / (alpha * B + KB), x, s), (0.05, 0.07, 10, 200, 2350, 0.1, 0.9), 0, 10),
    "AllostericShiftLog": (DR, lambda x, LogEC50, LogKb, Logalpha, B, A1, A2, p: logistic(A1, A2, p * (LogEC50 + log10((B / ten(LogKb) + 1) / (ten(Logalpha) * B / ten(LogKb) + 1)) - x)), (-5, -5, 1, 1e-6, 2, 92, 0.8), -9, -2),
    "Assoc1conc": (BI, lambda x, Koff, Kon, Hotnm, Bmax: assoc(x, Hotnm * NANO, Kon, Koff, Bmax), (0.01, 1.4e8, 1, 2130), 0, 30),
    "AssocThenDissoc": (BI, lambda x, Hotnm, Kon, Koff, Bmax, Time0, NS: NS + (assoc(x, Hotnm * NANO, Kon, Koff, Bmax) if x <= Time0 else assoc(Time0, Hotnm * NANO, Kon, Koff, Bmax) * exp(-Koff * (x - Time0))), (2, 1.9e7, 0.06, 743, 20, 24.5), 0, 60),
    "BellPlateau": (EK, lambda x, Vmaxlim, pKa, pKb, pKc, alpha: Vmaxlim * (alpha + ten(pKb - x)) / (1 + ten(pKa + pKb - 2 * x) + ten(pKb - x) + ten(x - pKc)), (100, 4, 6, 9, 0.3), 0, 12),
    "BellShaped": (EK, lambda x, Vmaxlim, pKa, pKb: Vmaxlim / (1 + ten(pKa - x) + ten(x - pKb)), (400, 5, 8), 0, 12),
    "BetaGrowthDecay": ("Growth", lambda x, ym, Te, Tm: ym * ((Te - x) / (Te - Tm) + 1) * (x / Te) ** (Te / (Te - Tm)), (90, 35, 18.4), 0, 50),
    "BiphasicConcentration": (DR, lambda x, Bt, Tp, EC501, EC502, s1, s2, p: Bt + p * (hill(Bt, Tp, EC501, x, s1) - Bt) + (1 - p) * (hill(Bt, Tp, EC502, x, s2) - Bt), (1, 100, 0.5, 5, 0.5, 5, 0.5), 0, 10),
    # corrected: the page has Km/A in the last bracket, its twin Catalytic2 has Ka
    "Catalytic": (EK, lambda x, Vmax, Km, Ka, A: (Vmax * x / Km) / (1 + Ka / A + x / Km * (1 + Ka / A)), (100, 2, 0.5, 1), 0.1, 10),
    "Catalytic2": (EK, lambda x, Vmax, Km, Ka, S: (Vmax * S / Km) / (1 + Ka / x + S / Km * (1 + Ka / x)), (500, 5, 1.2, 10), 0.1, 10),
    "ChemDena": (EK, chemical, (1, 0.05, -0.1, 0.02, 800, 500), -10, 10),
    "CompetitiveBinding": (BI, competitive_binding, (1e7, 2, 0.1, 4.8e6, 10, 0.0144, 1050), 0, 60),
    "CompetitiveFull": (EK, lambda x, Vmax, Km, Ki, I: Vmax / (1 + Km / x * (1 + I / Ki)), (10, 1.2, 0.8, 1), 0.1, 10),
    "CompetitiveFull2": (EK, lambda x, Vmax, Km, Ki, S: Vmax / (1 + Km / S * (1 + x / Ki)), (12, 2.5, 3, 1.5), 0, 10),
    "CompetitiveInhibition": (EK, lambda x, Vmax, Km, Ki, E, S: tight(Vmax / (Km / S + 1), E, x, Ki * (S / Km + 1)), (100, 5, 2, 1, 3), 0, 10),
    "CompetitiveInhibition2": (EK, lambda x, Vmax, Km, Ki, E, I: tight(Vmax / (Km / x + 1), E, I, Ki * (x / Km + 1)), (150, 4, 2, 1, 3), 0.1, 10),
    "CompetitivePartial": (EK, lambda x, Vmax, Km, Ki, I, alpha: Vmax / (1 + Km / x * (1 + I / Ki) / (1 + I / (alpha * Ki))), (100, 3, 2, 3, 4), 0.1, 10),
    "CompetitivePartial2": (EK, lambda x, Vmax, Km, Ki, S, alpha: Vmax / (1 + Km / S * (1 + x / Ki) / (1 + x / (alpha * Ki))), (100, 8, 2, 20, 4), 0, 10),
    "DoseResp5P": (DR, lambda x, A1, A2, LogEC50, p, s: A1 + (A2 - A1) / (ten(p * (LogEC50 + log10(2 ** (1 / s) - 1) / p - x)) + 1) ** s, (3, 94, -5, 0.7, 1.5), -10, 0),
    "DoseRespAbsIC50": (DR, lambda x, A1, A2, LogIC50, p, B: logistic(A1, A2, p * (LogIC50 - x) + log10((A2 - A1) / ((B + A2) / 2 - A1) - 1)), (2, 92, -5, -0.8, 1), -9, -1),
    "DoseRespEC": (DR, lambda x, LogECF, F, A1, A2, p: logistic(A1, A2, p * (LogECF - log10(F / (100 - F)) / p - x)), (-6, 20, 2, 92, 0.8), -9, -1),
    # corrected: the page repeats DoseRespEC; the list of LabTalk functions and the sample curve have the ratio
    "DoseRespShift": (DR, lambda x, LogEC50, ratio, A1, A2, p: logistic(A1, A2, p * (LogEC50 + log10(ratio) - x)), (-5, 2, 2, 92, 0.8), -9, -1),
    "DoubleExp": (EK, lambda x, ymax1, k1, ymax2, k2: ymax1 * exp(-k1 * x) + ymax2 * exp(-k2 * x), (70, 3, 30, 0.4), 0, 10),
    "DoubleExpOffset": (EK, lambda x, y0, ymax1, ymax2, k1, k2: y0 + ymax1 * exp(-k1 * x) + ymax2 * exp(-k2 * x), (5, 60, 35, 2.5, 0.2), 0, 10),
    "EC50Shift": (DR, lambda x, Bt, Tp, EC50, r, s: hill(Bt, Tp, EC50 * r, x, s), (0, 1, 5, 1, 3), 0, 20),
    "ECanything": (DR, lambda x, ECF, F, Bt, Tp, s: hill(Bt, Tp, ECF / (F / (100 - F)) ** (1 / s), x, s), (0.2, 80, 200, 3000, 0.9), 0, 10),
    "ExpAssoc1": (EX, lambda x, TD, Yb, A, Tau: Yb + A * (1 - exp(-(x - TD) / Tau)), (41, 64, 10, 50), 0, 300),
    "ExpAssoc2": (EX, lambda x, TD1, TD2, Yb, A1, A2, Tau1, Tau2: Yb + A1 * (1 - exp(-(x - TD1) / Tau1)) + up(x, TD2, A2, Tau2), (1, 48, 64, 6, 9, 10, 53), 0, 300),
    "ExpAssocDelay1": (EX, lambda x, TD, Yb, A, Tau: Yb + up(x, TD, A, Tau), (20, 64, 15, 67), 0, 300),
    "ExpAssocDelay2": (EX, lambda x, TD1, TD2, Yb, A1, A2, Tau1, Tau2: Yb + up(x, TD1, A1, Tau1) + up(x, TD2, A2, Tau2), (1, 48, 64, 6, 9, 10, 53), -20, 300),
    "ExpDecayDelay1": ("Expo", lambda x, TD, y0, Plateau, Tau: y0 if x < TD else Plateau + (y0 - Plateau) * exp(-(x - TD) / Tau), (10.7, 503, 2, 7), 0, 40),
    "ExpGrow3Dec2": (EX, grow3dec2, (0, 0.02, 0.07, 7e-6, 0.1, 8e-5, 0.09, 0.003, 0.2, 0.07, 0.04, 0.4), 1e-6, 0.1),
    "FirstOrder": (EK, lambda x, lmt, k: lmt * (1 - exp(-k * x)), (50, 0.8), 0, 10),
    "FirstOrderOffset": (EK, lambda x, lmt, k, offset: lmt * (1 - exp(-k * x)) + offset, (80, 0.5, 15), 0, 10),
    "FraserSuzuki": ("PFW", fraser_suzuki, (0, 2, 3, 0.5, 0.5), 1, 5),
    "GaddumSchildShift": (DR, lambda x, Bt, Tp, EC50, HS, SS, B, p: hill(Bt, Tp, ((B / ten(-p)) ** SS + 1) * EC50, x, HS), (1, 100, 0.1, 1, 0.1, 1, 0.1), 0, 10),
    "GaddumSchildShiftLog": (DR, lambda x, LogEC50, B, pA2, SchildSlope, A1, A2, p: logistic(A1, A2, p * (LogEC50 + log10((B / ten(-pA2)) ** SchildSlope + 1) - x)), (-5, 1e-6, 5, 2, 2, 92, 0.8), -9, -1),
    "Giddings": ("Peak Functions", giddings, (1, 5, 1, 5), 0, 20),
    "GompertzGrowth": ("Growth", lambda x, ym, y0, k: ym * (y0 / ym) ** exp(-k * x), (633, 3.64, 0.13), 0, 60),
    "Isoenzyme": (EK, lambda x, Vmax1, Vmax2, Km1, Km2: Vmax1 * (x / Km1) / (1 + x / Km1) + Vmax2 * (x / Km2) / (1 + x / Km2), (15, 8, 2, 1), 0, 20),
    "LinearQuadDeath": ("Expo", lambda x, y0, a, b: y0 * (1 - exp(-(a * x + b * x * x))), (1, 0.2, 0.3), 0, 5),
    "LinearQuadSurv": ("Expo", lambda x, y0, a, b: y0 * exp(-(a * x + b * x * x)), (1, 2, 3), 0, 5),
    "LineCross": ("Poly", lambda x, xc, yc, k: yc + k * (x - xc), (5, 2, 2), 0, 10),
    "LogisticGrowth": ("Growth", lambda x, ym, y0, k: ym * y0 / (y0 + (ym - y0) * exp(-k * x)), (621, 23.96, 0.2), 0, 50),
    "LogisticRichard5": (DR, lambda x, Bt, Tp, EC50, HS, s: Bt if x == 0 else Bt + (Tp - Bt) / (1 + (2 ** (1 / s) - 1) * (EC50 / x) ** HS) ** s, (100, 1000, 0.1, 0.5, 2), 0, 10),
    "Mixed": (EK, lambda x, Vmax, Km, Kas, Kac, A: Vmax * x / (Km * (1 + Kas / A + x / Km * (1 + Kac / A))), (200, 1.5, 0.5, 0.8, 2), 0, 10),
    "Mixed2": (EK, lambda x, Vmax, Km, Kas, Kac, S: Vmax * S / (Km * (1 + Kas / x + S / Km * (1 + Kac / x))), (300, 2.5, 0.6, 1, 5), 0.1, 10),
    "MixedFull": (EK, lambda x, Vmax, Km, Ki, I, alpha: Vmax / (Km / x * (1 + I / Ki) + (1 + I / (alpha * Ki))), (100, 2, 1, 5, 2.5), 0.1, 10),
    "MixedFull2": (EK, lambda x, Vmax, Km, Ki, S, alpha: Vmax / (Km / S * (1 + x / Ki) + (1 + x / (alpha * Ki))), (100, 2, 1, 5, 2.5), 0, 10),
    "MixedInhibition": (EK, lambda x, Vmax, Km, Ki, alpha, E, S: tight(Vmax / (Km / S + 1), E, x, Ki * (S / Km + 1) / (1 + S / (alpha * Km))), (150, 2, 0.2, 2.5, 1, 5), 0, 10),
    "MixedInhibition2": (EK, lambda x, Vmax, Km, Ki, alpha, E, I: tight(Vmax / (Km / x + 1), E, I, Ki * (x / Km + 1) / (1 + x / (alpha * Km))), (100, 0.5, 0.1, 2, 0.5, 1), 0.1, 10),
    "MixedPartial": (EK, lambda x, Vmax, Km, Ki, I, beta, alpha: Vmax * x * ((1 + beta * I / Ki) / (1 + I / (alpha * Ki))) / (x + Km * (1 + I / Ki) / (1 + I / (alpha * Ki))), (100, 8, 2, 5, 0.4, 4), 0, 50),
    "MixedPartial2": (EK, lambda x, Vmax, Km, Ki, S, beta, alpha: Vmax * S * ((1 + beta * x / Ki) / (1 + x / (alpha * Ki))) / (S + Km * (1 + x / Ki) / (1 + x / (alpha * Ki))), (120, 5, 2, 10, 0.5, 0.3), 0, 10),
    "NoncompetitiveFull": (EK, lambda x, Vmax, Ki, Km, I: Vmax / ((1 + I / Ki) * (1 + Km / x)), (10, 2, 2, 4), 0.1, 10),
    "NoncompetitiveFull2": (EK, lambda x, Vmax, Ki, Km, S: Vmax / ((1 + x / Ki) * (1 + Km / S)), (100, 2, 10, 4), 0, 10),
    "NoncompetitiveInhibition": (EK, lambda x, Vmax, Km, Ki, E, S: tight(Vmax / (Km / S + 1), E, x, Ki), (100, 1, 0.5, 2, 3), 0, 10),
    "NoncompetitiveInhibition2": (EK, lambda x, Vmax, Km, Ki, E, I: tight(Vmax * x / (Km + x), E, I, Ki), (200, 1.5, 0.02, 0.5, 1), 0, 10),
    # corrected: the text divides by 1 + beta I/Ki; the picture of the formula of the second one multiplies
    "NoncompetitivePartial": (EK, lambda x, Vmax, Km, Ki, I, beta: Vmax / ((1 + Km / x) * (1 + I / Ki) / (1 + I * beta / Ki)), (80, 4, 2, 8, 0.2), 0.1, 10),
    "NoncompetitivePartial2": (EK, lambda x, Vmax, Km, Ki, S, beta: Vmax / ((1 + Km / S) * (1 + x / Ki) / (1 + x * beta / Ki)), (80, 5, 1.5, 10, 0.4), 0, 10),
    "Nonessencial": (EK, lambda x, Vmax, Km, Ka, alpha, beta, A: Vmax * (1 + beta * A / (alpha * Ka)) / (Km / x * (1 + A / Ka) + (1 + A / (alpha * Ka))), (100, 2, 0.5, 0.5, 3, 1), 0.1, 10),
    "Nonessencial2": (EK, lambda x, Vmax, Km, Ka, alpha, beta, S: Vmax * (1 + beta * x / (alpha * Ka)) / (Km / S * (1 + x / Ka) + (1 + x / (alpha * Ka))), (50, 1, 0.5, 0.2, 5, 2), 0, 10),
    # corrected: the integral of the page starts at -x
    "NormalCDF": ("Statistics", lambda x, y0, A, xc, w: y0 + A * mp.ncdf((x - xc) / w), (0, 1, 0.5, 2), -6, 7),
    "OneSiteAlloModShift": (BI, lambda x, logalpha, logKb, KdHot, Allo, Bmax: Bmax * x / (x + KdHot * (ten(logKb) + Allo) / (ten(logKb) + ten(logalpha) * Allo)), (0.1, 1, 1, 1, 100), 0, 20),
    "OneSiteBindHS": (BI, lambda x, Bmax, k1, s: Bmax * x**s / (k1**s + x**s), (2, 1.1, 1.8), 0, 10),
    "OneSiteCompFitKi": (BI, lambda x, A1, A2, logKi, H1, H2: A2 + (A1 - A2) / (1 + ten(x - log10(ten(logKi) * (1 + H1 / H2)))), (10, 1, 0, 0, 1), -4, 4),
    "OneSiteHomologous": (BI, lambda x, logKd, Bmax, NS, HotnM: NS * HotnM + Bmax * HotnM / (HotnM + ten(x + 9) + ten(logKd + 9)), (-9, 1, 1, 1), -12, -6),
    "OneSiteLigandDepletion": (BI, ligand_depletion, (1, 10, 2, 10, 1, 2, 0.1), -3, 5),
    "OneSiteTotal": (BI, lambda x, Bg, NS, Bmax, K: Bg + NS * x + Bmax * x / (K + x), (1000, 3000, 5000, 2), 0, 10),
    "OneSiteTotalDepletion": (BI, total_depletion, (1, 1, 1e-4, 11, 30), 0, 10),
    "OperationalDepletion": (DR, lambda x, Em, B, Ka, Tau, n: B + (Em - B) / (1 + ((Ka + x) / (Tau * x)) ** n), (100, 0, 1, 10, 1), 0.001, 100),
    "OperationalDepletionLog": (DR, lambda x, logKa, logtau, n, B, Em: B + (Em - B) / (((ten(logKa) + ten(x)) / ten(logtau + x)) ** n + 1), (-4, 1.2, 0.8, 2, 102), -10, -1),
    "OrderedBiBiSequential": (EK, lambda x, Vmax, B, Ka, Kb: Vmax * x * B / (Ka * Kb + Kb * x + x * B), (150, 2, 0.6, 0.8), 0, 10),
    "OrderedBiBiSequential2": (EK, lambda x, Vmax, A, Ka, Kb: Vmax * A * x / (Ka * Kb + Kb * A + A * x), (250, 0.5, 0.2, 1.5), 0, 10),
    "PearsonIV": ("Peak Functions", pearson_iv, (1, 1, 1, 1, 1, 1), -10, 10),
    "PingPongBiBiSequential": (EK, lambda x, B, Kb, Ka, Vmax: Vmax * x * B / (Kb * x + Ka * B + x * B), (2, 2, 0.5, 450), 0, 10),
    "PingPongBiBiSequential2": (EK, lambda x, A, Kb, Ka, Vmax: Vmax * x * A / (Kb * A + Ka * x + x * A), (3, 2.5, 1, 800), 0, 10),
    "PIPlatt": (EX, lambda x, Pm, alpha: Pm * mp.tanh(alpha * x / Pm), (4.03, 0.03), 0, 300),
    "PIPlatt2": (EX, lambda x, Ps, alpha, beta: Ps * (1 - exp(-alpha * x / Ps)) * exp(-beta * x / Ps), (4.03, 0.03, 0.01), 0, 300),
    "PIWebb": (EX, lambda x, Pm, alpha: Pm * (1 - exp(-alpha * x / Pm)), (4.03, 0.03), 0, 300),
    "PlateauShaped": (EK, lambda x, Vmaxpla, Vmaxlim, pKa, pKb: (Vmaxpla + Vmaxlim * ten(x - pKb)) / (1 + ten(pKa - x) + ten(x - pKb)), (150, 600, 4, 7.5), 0, 11),
    "PWL2Hinge": ("Poly", lambda x, a, k1, x0, k2, s: a + k1 * (x - x0) + s * (k2 - k1) * ln(1 + exp((x - x0) / s)), (1, 2, 5, 5, 1), 0, 10),
    "RandomBiBiSequential": (EK, lambda x, Vmax, B, Ka, Kb, alpha: Vmax * x * B / (alpha * Ka * Kb + Kb * x + Ka * B + x * B), (400, 4, 0.6, 1.2, 0.2), 0, 10),
    "RandomBiBiSequential2": (EK, lambda x, Vmax, A, Ka, Kb, alpha: Vmax * A * x / (alpha * Ka * Kb + Kb * A + Ka * x + A * x), (600, 2, 0.8, 2, 0.25), 0, 10),
    "Sinc": ("Periodic", lambda x, A, w: A if x == 0 else A * mp.sin(2 * pi * x / w) / (2 * pi * x / w), (1, 2), 0, 9.7),
    "SingleExp": (EK, lambda x, ymax, k: ymax * exp(-k * x), (100, 0.3), 0, 10),
    "SingleExpOffset": (EK, lambda x, ymax, y0, k: y0 + ymax * exp(-k * x), (85, 15, 0.5), 0, 10),
    "SinglepKaFalling": (EK, lambda x, Vmaxlim, pKa: Vmaxlim / (1 + ten(x - pKa)), (300, 6.5), 0, 14),
    "SinglepKaOffset": (EK, lambda x, Vlim1, Vlim2, pKa: (Vlim1 + Vlim2 * ten(x - pKa)) / (1 + ten(x - pKa)), (100, 500, 6.5), 0, 14),
    "SinglepKaRising": (EK, lambda x, Vmaxlim, pKa: Vmaxlim / (1 + ten(pKa - x)), (300, 6.5), 0, 14),
    "Specific": (EK, lambda x, Vmax, Km, Ka, A: (Vmax * x / Km) / (1 + x / Km + Ka / A), (120, 1.5, 0.5, 1), 0, 10),
    "Specific2": (EK, lambda x, Vmax, Km, Ka, S: (Vmax * S / Km) / (1 + S / Km + Ka / x), (100, 1, 0.5, 2), 0.1, 10),
    "SquareWave": ("Waveform", lambda x, a, b, x0, T: a if (x - x0) / T - mp.floor((x - x0) / T) <= 0.5 else b, (3, 1, 0.1, 2), -3, 5),
    "SquareWaveMod": ("Waveform", lambda x, a, b, x0, duty, T: a if (x - x0) / T - mp.floor((x - x0) / T) <= duty else b, (3, 1, 0.1, 0.6, 2), -3, 5),
    "SubstrateActivationOrdered": (EK, lambda x, Vmax, Ks, alpha: Vmax * (x / Ks) ** 2 / (alpha * (1 + x / Ks + (x / Ks) ** 2 / alpha)), (100, 1, 0.8), 0, 10),
    "SubstrateActivationRandom": (EK, lambda x, Vmax, Ks, alpha: Vmax * (x / Ks) ** 2 / (alpha * (1 + x / Ks + x / (Ks * alpha) + (x / Ks) ** 2 / alpha)), (1000, 0.5, 1), 0, 10),
    "ThermDena": (EK, thermal, (0.8, 0.001, -0.2, 0.001, 55, 80000, 1000), 20, 90),
    "TightInhib": ("Enzyme Kinetics", lambda x, V, Et, Ki, S, Km: V * (-(Et + Ki * (S / Km + 1) + x - sqrt(-4 * Et * x + (Et + Ki * (S / Km + 1) + x) ** 2)) / (2 * Et) + 1), (1, 2e-4, 1e-6, 20, 10), 0, 5e-4),
    "TwoSiteCompFitKi": (BI, two_site_ki, (10, 1, 2, 1, 0.5, 0, 1, 1), -3, 6),
    "TwoSiteTotal": (BI, lambda x, Bg, NS, Bmax1, Bmax2, K1, K2: Bg + NS * x + Bmax1 * x / (K1 + x) + Bmax2 * x / (K2 + x), (1, 2, 1, 2, 2, 1), 0, 10),
    "UncompetitiveFull": (EK, lambda x, Vmax, Km, Ki, I: Vmax / (1 + I / Ki + Km / x), (100, 10, 2, 5), 0.1, 10),
    "UncompetitiveFull2": (EK, lambda x, Vmax, Km, Ki, S: Vmax / (1 + x / Ki + Km / S), (100, 8, 2, 20), 0, 10),
    "UncompetitiveInhibition": (EK, lambda x, Vmax, Km, Ki, E, S: tight(Vmax / (Km / S + 1), E, x, Ki * (Km / S + 1)), (100, 5, 0.05, 2, 4), 0, 10),
    # corrected: the page repeats the first one, which has no parameter I
    "UncompetitiveInhibition2": (EK, lambda x, Vmax, Km, Ki, E, I: tight(Vmax / (Km / x + 1), E, I, Ki * (Km / x + 1)), (200, 2, 0.5, 1, 2), 0.1, 10),
    "UncompetitivePartial": (EK, lambda x, Vmax, Km, Ki, I, beta: Vmax * (1 + beta * I / Ki) / (1 + I / Ki + Km / x), (100, 1.5, 1, 2, 3), 0.1, 10),
    "UncompetitivePartial2": (EK, lambda x, Vmax, Km, Ki, S, beta: Vmax * (1 + beta * x / Ki) / (1 + x / Ki + Km / S), (200, 1, 1.5, 2, 0.25), 0, 10),
}
POINTS = 11
# One factor for each parameter place; a value of 0 becomes the factor itself.
FACTORS = (1.13, 0.87, 1.21, 0.94, 1.07, 0.79, 1.17, 0.91, 1.09, 0.83, 1.19, 0.97)


def main():
    out = {}
    for name, (category, f, sample, lo, hi) in FUNCTIONS.items():
        names = list(inspect.signature(f).parameters)[1:]
        assert len(names) == len(sample), name
        cases = []
        for values in (sample, [round(v * k, 12) if v else k for v, k in zip(sample, FACTORS)]):
            values = [float(v) for v in values]
            xs = [lo + (hi - lo) * i / (POINTS - 1) for i in range(POINTS)]
            ys = [f(mp.mpf(x), *map(mp.mpf, values)) for x in xs]
            ys = [None if isinstance(y, mp.mpc) else float(y) for y in ys]
            cases.append({"values": values, "x": xs, "y": ys})
        out[name] = {"category": category, "params": names, "cases": cases}
    print("{\n" + ",\n".join(f"{json.dumps(k)}: {json.dumps(v)}" for k, v in out.items()) + "\n}")


if __name__ == "__main__":
    main()
