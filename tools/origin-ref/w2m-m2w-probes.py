"""Writes the LabTalk line files of T726 (docs/spec/matrices.md section 5): the w2m even-spacing
tolerance sweep and the m2w label-row probes. Run each output with
`run-labtalk-safe.ps1 -Script <file> -WorkDir <dir> -TimeoutSec 60` and read the [True]/[False] of
every w2m line (accepted/refused) and the printed `q$` label rows.

    python w2m-m2w-probes.py OUTDIR
"""

import os
import sys

# X values in the first data row; each with the tolerances to try (percent).
TOL_SETS = {
    "A": ([0, 1, 2, 3.1], [6 + 0.005 * i for i in range(201)]),
    "B": ([0, 1000, 2000, 3100], range(1, 101)),
    "J": ([0, 1.2, 2.4, 3.2, 4], range(1, 101)),
    "K": ([0, 1, 2, 3, 4, 5.5], [36 + 0.01 * i for i in range(101)]),
    "L": ([0, 0.8, 1.6, 2.8, 4], range(1, 101)),
    "N": ([3.1, 2, 1, 0], [3 + 0.005 * i for i in range(101)]),
    "Q": ([0, 1, 2, 3, 4, 5, 6, 7, 8, 10], range(1, 101)),
    "R": ([0, 1, 2, 2.5, 3.5, 4.5], [10 + 0.01 * i for i in range(201)]),
    "S": ([4.5, 3.5, 2.5, 2, 1, 0], range(5, 60)),
    "T": ([0, -1, -2, -3.1], range(1, 10)),
    "U": ([10, 9, 8, 6.8], [6 + 0.01 * i for i in range(101)]),
}


def tolerance_lines():
    out = []
    for name, (xs, tols) in TOL_SETS.items():
        cols = [[0, 100, 200, 300]] + [[x, 1 + i, 2 + i, 3 + i] for i, x in enumerate(xs)]
        out += ["newbook;", f"string s{name}$=page.name$;"]
        for k, c in enumerate(cols):
            if k:
                out.append("wks.addcol();")
            out.append(f"col({k + 1}) = {{{', '.join(str(v) for v in c)}}};")
        for lr in ("", " lr:=1"):
            for t in tols:
                t = round(t, 4)
                out += [
                    f"win -a %(s{name}$);",
                    f'string cn$="T {name}{lr} tol={t}";',
                    f"w2m xy:=xcol xlabel:=row1 ycol:=1{lr} tol:={t};",
                    f"string pn$=page.name$; if(pn$ != s{name}$) win -cd %H;",
                ]
    return out


def m2w_lines():
    out = []

    def matrix(x1, x2, cols=4):
        out.extend(
            [
                "newbook mat:=1;",
                f"mdim cols:={cols} rows:=3 x1:={x1} x2:={x2} y1:=1 y2:=3;",
                'msetvalue formula:="i*10+j";',
            ]
        )

    def label(row):
        out.append(f'string q$ = ""; for(int c=1;c<=wks.ncols;c++){{ q$ = q$ + "[" + wcol(c)[{row}]$ + "] "; }}')
        out.extend([f'string cn$="LAB {row}";', "$q$"])

    for case in [
        "m2w method:=direct xy:=xcol xlabel:=row1 ycol:=1;",
        "m2w method:=direct xy:=ycol ylabel:=row1 xcol:=1;",
        "m2w method:=direct xy:=xcol xlabel:=syspara sysparam:=p1 ycol:=1;",
        "m2w method:=direct xy:=xcol xlabel:=userpara userdef:=Freq ycol:=1;",
        "m2w method:=direct xy:=xcol xlabel:=userpara ycol:=0;",
        "m2w method:=direct xy:=ycol ylabel:=userpara userdef:=Temp xcol:=1;",
    ]:
        matrix(10, 40)
        out.append(case)
        out.extend(f"?wks.col{c}.type" for c in range(1, 6))
        out.extend(["$wks.userParam1$", "?wks.userParam1"])
        for row in ("P1", "D1"):
            label(row)
    pairs = [(0.0001, 0.00001), (0.001, -0.5), (123456789012345, 1e14), (1e13, 12345678901234.5), (2.5e-5, 1e15),
             (33333.333333333336, 0.1), (1.5, 1.5e-4), (99999.99999999999, 0.30000000000000004), (1e16, 2e-9)]
    for a, b in pairs:
        out.append(f'string cn$="PAIR {a!r} {b!r}";')
        matrix(repr(a), repr(b), cols=2)
        out.append("m2w method:=direct xy:=xcol xlabel:=syspara sysparam:=p1 ycol:=0;")
        label("P1")
    return out


def main():
    outdir = sys.argv[1] if len(sys.argv) > 1 else "."
    for name, lines in (("w2m-tolerance.lines.txt", tolerance_lines()), ("m2w-labels.lines.txt", m2w_lines())):
        with open(os.path.join(outdir, name), "w") as f:
            f.write("\n".join(lines) + "\n")


if __name__ == "__main__":
    main()
