"""Writes calendar.tsv: weeks, parts and differences of dates from 1900 to 2100 computed with Python's datetime."""
import calendar, datetime as dt, random, pathlib

def num(d):
    """The date number (Julian day number) of a date."""
    return d.toordinal() + 1721424

def week(d, monday, iso):
    start = lambda x: x - dt.timedelta(days=(x.weekday() if monday else (x.weekday() + 1) % 7))
    if not iso:
        return (start(d) - start(dt.date(d.year, 1, 1))).days // 7 + 1
    fourth = start(d) + dt.timedelta(days=3)
    return (fourth - dt.date(fourth.year, 1, 1)).days // 7 + 1

def months(a, b):
    """Complete months from a to b: a month is complete when the day of the month is reached."""
    return (b.year - a.year) * 12 + b.month - a.month - (b.day < a.day)

def md(a, b):
    if b.day >= a.day:
        return b.day - a.day
    y, m = (b.year - 1, 12) if b.month == 1 else (b.year, b.month - 1)
    return b.day + max(calendar.monthrange(y, m)[1] - a.day, 0)

random.seed(809)
span = (dt.date(2100, 12, 31) - dt.date(1900, 1, 1)).days
pick = lambda: dt.date(1900, 1, 1) + dt.timedelta(days=random.randint(0, span))
# The turns of the year, where the week numbers differ, and random days.
days = [dt.date(y, 1, 1) + dt.timedelta(days=k) for y in (1901, 1999, 2000, 2015, 2021, 2022, 2023, 2024, 2027) for k in range(-4, 5)]
days += [pick() for _ in range(120)]
out = ["# made by calendar.py"]
for d in days:
    n = num(d)
    assert week(d, True, True) == d.isocalendar()[1], d
    out.append(f"weeknum({n})\t{week(d, False, False)}")
    out.append(f"weeknum({n}, 2)\t{week(d, True, False)}")
    out.append(f"weeknum({n}, 1, 2)\t{week(d, False, True)}")
    out.append(f"weeknum({n}, 2, 2)\t{d.isocalendar()[1]}")
    out.append(f"datepart(ww, {n}, 2)\t{week(d, True, False)}")
    out.append(f"datepart(y, {n}.25)\t{d.timetuple().tm_yday}")
    out.append(f"quarter({n})\t{(d.month + 2) // 3}")
    out.append(f"weekday({n}, 2)\t{d.weekday()}")
    out.append(f"date(\"{d.strftime('%m/%d/%Y')}\")\t{n}")
    out.append(f"date(\"{d.strftime('%d %B %Y')}\", \"dd MMMM yyyy\")\t{n}")
pairs = [(dt.date(2021, 1, 31), dt.date(2021, 3, 1)), (dt.date(2020, 2, 29), dt.date(2021, 2, 28)),
         (dt.date(2001, 1, 1), dt.date(2003, 1, 1)), (dt.date(2024, 5, 5), dt.date(2024, 5, 5))]
pairs += [tuple(sorted((pick(), pick()))) for _ in range(220)]
for a, b in pairs:
    m = months(a, b)
    for unit, v in (("Y", m // 12), ("M", m), ("D", (b - a).days), ("YM", m % 12), ("MD", md(a, b))):
        out.append(f"datedif({num(a)}, {num(b)}, \"{unit}\")\t{v}")
pathlib.Path(__file__).with_suffix(".tsv").write_text("\n".join(out) + "\n")
