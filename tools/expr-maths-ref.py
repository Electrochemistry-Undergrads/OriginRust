"""Reference values for the maths functions of T785 (crates/expr/tests/it/maths_reference.rs).

Usage: python tools/expr-maths-ref.py [cases per function] [seed] > crates/expr/tests/fixtures/maths_reference.tsv

Each line is a formula and its value, `nan` for a missing one. Rounding comes from Python's decimal module on the
shortest decimal text of the double, counts from exact integers, the rest from mpmath with 60 digits, and units from
fractions of the definitions (checked against scipy.constants where scipy has the unit).
"""

import math
import random
import sys
from decimal import ROUND_CEILING, ROUND_FLOOR, ROUND_HALF_UP, Decimal, getcontext
from fractions import Fraction as F

import mpmath as mp
import scipy.constants as sc
from scipy.special import factorial2

getcontext().prec = 400
mp.mp.dps = 60
CASES = int(sys.argv[1]) if len(sys.argv) > 1 else 12
random.seed(int(sys.argv[2]) if len(sys.argv) > 2 else 785)


def out(formula, value):
    try:
        v = float(value)
    except OverflowError:
        v = math.inf
    print(f"{formula}\t{'nan' if math.isnan(v) or math.isinf(v) else repr(v)}")


def number(low=-3, high=4):
    """A number as people type them: a few digits, any size, any sign."""
    digits = random.choice([1, 2, 3, 4, 8, 17])
    x = random.choice([-1, 1]) * random.random() * 10 ** random.randint(low, high)
    return float(f"{x:.{digits}g}")


# --- rounding ---------------------------------------------------------------------------------
def quantum(n):
    return Decimal(1).scaleb(-n)


def multiple(x, s, how):
    return (Decimal(repr(x)) / Decimal(repr(s))).to_integral_value(how) * Decimal(repr(s))


for _ in range(CASES * 4):
    n = random.randint(-2, 6)
    # Half the cases end in a 5 right behind the last digit kept.
    x = number() if random.random() < 0.5 else float(f"{random.randint(-9999, 9999)}5e{-n - 1}")
    out(f"round({x!r}, {n})", Decimal(repr(x)).quantize(quantum(n), ROUND_HALF_UP) + 0)
    p = random.randint(1, 8)
    d = Decimal(repr(x))
    out(f"prec({x!r}, {p})", 0 if x == 0 else d.quantize(quantum(p - 1 - d.adjusted()), ROUND_HALF_UP))
    s = abs(random.choice([number(-2, 2), 0.1, 0.25, 0.2, 5.0, 0.01])) or 1.0
    if random.random() < 0.4:
        x = float(f"{random.randint(-500, 500) * s:.12g}")  # a multiple of s, or next to one
    out(f"ceil({x!r}, {s!r})", multiple(x, s, ROUND_CEILING) + 0)
    out(f"floor({x!r}, {s!r})", multiple(x, s, ROUND_FLOOR) + 0)
    if x < 0:
        out(f"ceil({x!r}, {-s!r})", multiple(x, s, ROUND_FLOOR) + 0)
        out(f"floor({x!r}, {-s!r})", multiple(x, s, ROUND_CEILING) + 0)

# --- remainders -------------------------------------------------------------------------------
for _ in range(CASES):
    x, y = number(), number(-1, 2) or 1.0
    out(f"rmod({x!r}, {y!r})", math.fmod(x, y))
    out(f"rmod2({x!r}, {y!r})", math.fmod(x, y) + (y if math.fmod(x, y) * y < 0 else 0))
    n, m = random.randint(-10**6, 10**6), random.choice([-1, 1]) * random.randint(1, 999)
    out(f"mod({n}, {m})", math.fmod(n, m))
    out(f"mod2({n}, {m})", n % m)

# --- counting ---------------------------------------------------------------------------------
for _ in range(CASES):
    n = random.choice([10, 60, 170, 1000, 10**6])
    n = random.randint(1, n)
    k = random.randint(0, min(n, 1200)) if random.random() < 0.5 else random.randint(0, min(n, 12))
    # Past the doubles the function is missing.
    out(f"combine({n}, {k})", F(math.comb(n, k)))
    out(f"combina({n}, {k})", F(math.comb(n + k - 1, k)))
    out(f"permut({n}, {k})", F(math.perm(n, k)))
    a, b = random.randint(1, 30), random.randint(0, 20)
    out(f"permutationa({a}, {b})", a**b)
    a, b, c = (random.randint(-10**9, 10**9) for _ in range(3))
    g = random.randint(2, 500)
    out(f"gcd({a * g}, {b * g}, {c * g})", math.gcd(a, b, c) * g)
for n in [2, 7, 25, 58, 299]:
    exact = math.prod(range(n, 0, -2))
    assert abs(factorial2(n) / float(exact) - 1) < 1e-10
    out(f"factdouble({n})", exact)

# --- trigonometric ----------------------------------------------------------------------------
UNARY = {
    "expm1": mp.expm1,
    "ln1p": lambda x: mp.log1p(x) if x > -1 else mp.nan,
    "cot": mp.cot,
    "csc": mp.csc,
    "secant": mp.sec,
    "acot": lambda x: mp.pi / 2 - mp.atan(x),
    "coth": mp.coth,
    "csch": lambda x: mp.csch(x) if abs(mp.sinh(x)) < sys.float_info.max else mp.nan,
    "sech": lambda x: mp.sech(x) if mp.cosh(x) < sys.float_info.max else mp.nan,
    "acsch": mp.acsch,
    "acsc": lambda x: mp.acsc(x) if abs(x) >= 1 else mp.nan,
    "asec": lambda x: mp.asec(x) if abs(x) >= 1 else mp.nan,
    "acoth": lambda x: mp.acoth(x) if abs(x) > 1 else mp.nan,
    "asech": lambda x: mp.asech(x) if 0 < x <= 1 else mp.nan,
}
NEAR_ONE = [1.0 + 1e-13, -1.0 - 1e-13, 1.0 - 1e-13, 1e-12, 1e12]
for name, f in UNARY.items():
    for x in NEAR_ONE + [number(-2, 3) or 1.0 for _ in range(CASES)]:
        out(f"{name}({x!r})", f(mp.mpf(x)))


# --- angles and distances ---------------------------------------------------------------------
def sphere(lon1, lat1, lon2, lat2, r):
    a, b, c, d = (mp.radians(mp.mpf(v)) for v in (lon1, lat1, lon2, lat2))
    p = [mp.cos(b) * mp.cos(a), mp.cos(b) * mp.sin(a), mp.sin(b)]
    q = [mp.cos(d) * mp.cos(c), mp.cos(d) * mp.sin(c), mp.sin(d)]
    apart = mp.sqrt(sum((s - t) ** 2 for s, t in zip(p, q)))
    return 2 * r * mp.asin(min(apart / 2, mp.mpf(1)))


for i in range(CASES):
    x1, y1, x2, y2 = (random.randint(-50, 50) / 4 for _ in range(4))
    if (x1, y1) == (x2, y2):
        x2 += 1
    turn = mp.atan2(mp.mpf(y2 - y1), mp.mpf(x2 - x1)) % (2 * mp.pi)
    out(f"angleint1({x1}, {y1}, {x2}, {y2}, 1, 1)", mp.degrees(turn))
    out(f"angle({x2 - x1}, {y2 - y1})", turn)
    line = turn % mp.pi
    out(f"angleint1({x1}, {y1}, {x2}, {y2})", line - mp.pi if line > mp.pi / 2 + mp.mpf(10) ** -40 else line)
    p = [number(-1, 3) for _ in range(6)]
    out(
        f"distance3d({', '.join(map(repr, p))})",
        mp.sqrt(sum((mp.mpf(p[k + 3]) - mp.mpf(p[k])) ** 2 for k in range(3))),
    )
    lon1, lat1 = random.uniform(-180, 180), random.uniform(-89, 89)
    lon2, lat2 = random.uniform(-180, 180), random.uniform(-89, 89)
    if i % 3 == 0:
        lon2, lat2 = lon1 + 2.0**-20, lat1 - 2.0**-21  # next to each other
    if i % 3 == 1:
        lon2, lat2 = lon1 + 180 + 2.0**-20, -lat1  # nearly opposite
    out(
        f"haversinedistance({lon1!r}, {lat1!r}, {lon2!r}, {lat2!r}, 6371)",
        sphere(lon1, lat1, lon2, lat2, 6371),
    )

# --- bits and number systems --------------------------------------------------------------------
DIGITS = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ"


def based(n, r):
    s = ""
    while n or not s:
        n, d = divmod(n, r)
        s = DIGITS[d] + s
    return s


for _ in range(CASES):
    a, b = random.getrandbits(48), random.getrandbits(48)
    out(f"bitand({a}, {b})", a & b)
    out(f"bitor({a}, {-b})", a | -b)
    out(f"bitxor({a}, {b})", a ^ b)
    s = random.randint(0, 5)
    out(f"bitlshift({a}, {s})", a << s)
    out(f"bitrshift({a}, {s * 9})", a >> (s * 9))
    r = random.randint(2, 36)
    out(f'decimal("{based(a, r)}", {r})', a)
    c = random.getrandbits(31)
    out(f'base({c}, {r}) == "{based(c, r)}"', 1)
    out(f'dec2hex({a}) == "{a:X}"', 1)
    n = random.randint(-512, 511)
    out(f'dec2bin({n}) == "{n & 1023 if n < 0 else n:b}"', 1)
    out(f'bin2dec("{n & 1023 if n < 0 else n:b}")', n)
    out(f'hex2dec("0x{b:x}")', b)

# --- units --------------------------------------------------------------------------------------
LB, G0, INCH = F("453.59237"), F("9.80665"), F("0.0254")
FOOT = 12 * INCH
LBF = LB / 1000 * G0
US_FOOT = F(1200, 3937)
LY = F(9460730472580800)
GAL = 231 * INCH**3 * 1000
HP = 550 * FOOT * LBF
EV = F("1.60217646e-19")
UNITS = [
    {  # g
        "g": 1, "sg": LBF / FOOT * 1000, "lbm": LB, "u": F("1.66053906660e-24"), "ozm": LB / 16, "grain": LB / 7000,
        "cwt": 100 * LB, "shweight": 100 * LB, "uk_cwt": 112 * LB, "lcwt": 112 * LB, "hweight": 112 * LB,
        "stone": 14 * LB, "ton": 2000 * LB, "uk_ton": 2240 * LB, "LTON": 2240 * LB, "brton": 2240 * LB, "kg": 1000,
    },
    {  # m
        "m": 1, "mi": 5280 * FOOT, "Nmi": 1852, "in": INCH, "ft": FOOT, "yd": 3 * FOOT, "ang": F(1, 10**10),
        "pica": INCH / 6, "Pica": INCH / 72, "ell": 45 * INCH, "ly": LY, "parsec": F(30856775814913673),
        "pc": F(30856775814913673), "survey_mi": 5280 * US_FOOT, "nm": F(1, 10**9), "kly": 1000 * LY,
    },
    {"yr": F("365.25") * 86400, "day": 86400, "hr": 3600, "mn": 60, "sec": 1, "msec": F(1, 1000)},
    {
        "Pa": 1, "p": 1, "atm": 101325, "at": 101325, "mmHg": F("133.322387415"), "psi": LBF / INCH**2,
        "Torr": F(101325, 760), "kPa": 1000,
    },
    {"N": 1, "dyn": F(1, 10**5), "dy": F(1, 10**5), "lbf": LBF, "pond": G0 / 1000, "MN": 10**6},
    {
        "J": 1, "e": F(1, 10**7), "c": F("4.184"), "cal": F("4.1868"), "eV": EV, "ev": EV, "HPh": HP * 3600,
        "hh": HP * 3600, "Wh": 3600, "wh": 3600, "flb": FOOT * LBF, "BTU": F("1055.05585262"),
        "btu": F("1055.05585262"), "kcal": F("4186.8"), "kWh": 3600000, "MeV": EV * 10**6,
    },
    {"HP": HP, "h": HP, "W": 1, "w": 1, "PS": 75 * G0, "kW": 1000},
    {"T": 1, "ga": F(1, 10**4), "mT": F(1, 1000)},
    {
        "l": 1, "lt": 1, "ml": F(1, 1000), "gal": GAL, "qt": GAL / 4, "pt": GAL / 8, "us_pt": GAL / 8, "cup": GAL / 16,
        "oz": GAL / 128, "tbs": GAL / 256, "tsp": GAL / 768, "uk_pt": F("4.54609") / 8,
    },
    {
        "m2": 1, "m^2": 1, "uk_acre": 43560 * FOOT**2, "us_acre": 43560 * US_FOOT**2, "ang2": F(1, 10**20), "ar": 100,
        "ft2": FOOT**2, "ft^2": FOOT**2, "ha": 10**4, "in2": INCH**2, "ly2": LY**2, "Morgen": 2500,
        "mi2": (5280 * FOOT) ** 2, "Nmi2": 1852**2, "Picapt2": (INCH / 72) ** 2, "Pica2": (INCH / 72) ** 2,
        "yd2": (3 * FOOT) ** 2, "km2": 10**6, "cm^2": F(1, 10**4),
    },
    {"bit": 1, "byte": 8, "kbit": 1000, "kibit": 1024, "Gibyte": 8 * 2**30, "Mbyte": 8 * 10**6},
    {
        "m/s": 1, "m/sec": 1, "admkn": 6080 * FOOT / 3600, "kn": F(1852, 3600), "m/h": F(1, 3600), "m/hr": F(1, 3600),
        "mph": 5280 * FOOT / 3600, "km/h": F(1000, 3600),
    },
]
SCIPY = {
    "lbm": sc.lb * 1000, "stone": sc.stone * 1000, "grain": sc.grain * 1000, "sg": sc.slug * 1000, "mi": sc.mile,
    "survey_mi": sc.survey_mile, "ly": sc.light_year, "parsec": sc.parsec, "Pica": sc.point, "psi": sc.psi,
    "mmHg": sc.mmHg, "lbf": sc.lbf, "HP": sc.hp, "BTU": sc.Btu, "uk_acre": sc.acre, "yr": sc.Julian_year,
    "gal": sc.gallon * 1000, "oz": sc.fluid_ounce * 1000, "mph": sc.mph, "kn": sc.knot, "ang": sc.angstrom,
}
for table in UNITS:
    for name, size in table.items():
        if name in SCIPY and name != "mmHg":
            assert abs(float(size) / SCIPY[name] - 1) < 1e-12, (name, float(size), SCIPY[name])
    names = list(table)
    for a in names:
        b = random.choice(names)
        x = number()
        out(f'convert({x!r}, "{a}", "{b}")', F(repr(x)) * table[a] / table[b])

ZERO = F("273.15")
TO_KELVIN = {
    "C": lambda t: t + ZERO, "Cel": lambda t: t + ZERO, "K": lambda t: t, "kel": lambda t: t,
    "F": lambda t: (t - 32) * F(5, 9) + ZERO, "fah": lambda t: (t - 32) * F(5, 9) + ZERO,
    "Rank": lambda t: t * F(5, 9), "Reau": lambda t: t * F(5, 4) + ZERO, "mK": lambda t: t / 1000,
}
FROM_KELVIN = {
    "C": lambda k: k - ZERO, "Cel": lambda k: k - ZERO, "K": lambda k: k, "kel": lambda k: k,
    "F": lambda k: (k - ZERO) * F(9, 5) + 32, "fah": lambda k: (k - ZERO) * F(9, 5) + 32,
    "Rank": lambda k: k * F(9, 5), "Reau": lambda k: (k - ZERO) * F(4, 5), "mK": lambda k: k * 1000,
}
for a in TO_KELVIN:
    for b in random.sample(list(FROM_KELVIN), 4):
        x = number(0, 3)
        out(f'convert({x!r}, "{a}", "{b}")', FROM_KELVIN[b](TO_KELVIN[a](F(repr(x)))))
