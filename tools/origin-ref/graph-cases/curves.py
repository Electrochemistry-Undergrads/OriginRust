"""Curve, column, bar and area graphs for graph-compare.py: python curves.py DIR writes DIR/scripts."""
import os, sys
B = os.path.abspath(sys.argv[1])
os.makedirs(os.path.join(B, "scripts"), exist_ok=True)
def head(ncols, nrows):
    return ["newbook name:=D sheet:=1 option:=lsname;", f"wks.ncols = {ncols}; wks.nrows = {nrows};"]
def base(extra=()):
    L = head(5, 12)
    L += ["loop(r, 1, 12) { cell(r,1) = r; cell(r,2) = 10 + 8*sin(r/2) + r; cell(r,3) = 25 - 1.3*r + 3*cos(r); cell(r,4) = 4 + 0.15*r*r; cell(r,5) = 0.8 + 0.1*r; }"]
    L += ['col(A)[L]$="Time"; col(A)[U]$="s";', 'col(B)[L]$="Voltage"; col(B)[U]$="mV";',
          'col(C)[L]$="Current"; col(C)[U]$="mA"; col(D)[L]$="Power";']
    L += list(extra)
    return L
def plot(iy, t, tpl, name="G"):
    return f"plotxy iy:={iy} plot:={t} ogl:=[<new template:={tpl} name:={name}>];"
G = {}
def g(name, lines): G[name] = lines
g("g01_line", base() + [plot("(1,2)",200,"line")])
g("g02_line3", base() + [plot("(1,2:4)",200,"line")])
g("g03_scatter3", base() + [plot("(1,2:4)",201,"scatter")])
g("g04_linesym3", base() + [plot("(1,2:4)",202,"linesymb")])
g("g05_column", base() + [plot("(1,2)",203,"column")])
g("g06_column3", base() + [plot("(1,2:4)",203,"column")])
g("g07_bar3", base() + [plot("(1,2:4)",215,"bar")])
g("g08_stackcol", base() + [plot("(1,2:4)",213,"STACKCOLUMN")])
g("g09_stackbar", base() + [plot("(1,2:4)",216,"STACKBAR")])
g("g10_percol", base() + [plot("(1,2:4)",213,"StackColP")])
g("g11_perbar", base() + [plot("(1,2:4)",216,"StackBarP")])
g("g12_area", base() + [plot("(1,2)",204,"area")])
g("g13_stackarea", base() + [plot("(1,2:4)",204,"STACKAREA")])
g("g14_fillarea", base() + [plot("(1,2:3)",204,"FILLAREA")])
g("g15_errbar", base(["wks.col3.type = 3; loop(r,1,12){cell(r,3) = 0.5+0.2*r;}"]) + [plot("(1,2,3)",202,"ERRBAR")])
g("g16_colerr", base(["wks.col3.type = 3; loop(r,1,12){cell(r,3) = 0.5+0.2*r;}"]) + [plot("(1,2,3)",203,"column")])
g("g17_logy", base(["loop(r,1,12){cell(r,2) = 10^(r/3);}"]) + [plot("(1,2)",202,"linesymb"), "layer.y.type = 2; rescale;"])
g("g18_loglog", base(["loop(r,1,12){cell(r,1) = 10^((r-1)/3); cell(r,2) = 3*cell(r,1)^1.5;}"]) + [plot("(1,2)",201,"scatter"), "layer.x.type = 2; layer.y.type = 2; rescale;"])
g("g19_recip", base(["loop(r,1,12){cell(r,1) = 250+25*r; cell(r,2) = 1000/cell(r,1)*3+r*0.1;}"]) + [plot("(1,2)",202,"linesymb"), "layer.x.type = 5; rescale;"])
g("g20_ln", base(["loop(r,1,12){cell(r,2) = exp(r/2);}"]) + [plot("(1,2)",202,"linesymb"), "layer.y.type = 8; rescale;"])
g("g21_date", base(["wks.col1.format = 4; wks.col1.subformat = 1; loop(r,1,12){cell(r,1) = date(1/1/2024) + (r-1)*31;}"]) + [plot("(1,2)",202,"linesymb")])
g("g22_time", base(["wks.col1.format = 3; wks.col1.subformat = 1; loop(r,1,12){cell(r,1) = (8 + (r-1)*0.5)/24;}"]) + [plot("(1,2)",200,"line")])
cats = 'col(A)={1,2,3,4,5}; range ra=col(A); wks.col1.format = 2; col(A)[1]$="Alpha"; col(A)[2]$="Beta"; col(A)[3]$="Gamma"; col(A)[4]$="Delta"; col(A)[5]$="Epsilon";'
def catbase():
    L = head(3,5) + ["wks.col1.format = 2;"] + [f'col(A)[{i+1}]$="{n}";' for i,n in enumerate(["Alpha","Beta","Gamma","Delta","Epsilon"])]
    L += ["col(B)={12,19,7,15,22}; col(C)={8,14,11,9,17};", 'col(A)[L]$="Sample"; col(B)[L]$="Yield"; col(B)[U]$="%"; col(C)[L]$="Purity";']
    return L
g("g23_cat_col", catbase() + [plot("(1,2:3)",203,"column")])
g("g24_cat_line", catbase() + [plot("(1,2:3)",202,"linesymb")])
g("g25_doubley", base(["loop(r,1,12){cell(r,3) = 1000 + 300*cos(r/2);}"]) + [plot("(1,2:3)",202,"DOUBLEY")])
g("g26_3y", base(["loop(r,1,12){cell(r,3) = 1000 + 300*cos(r/2);}"]) + [plot("(1,2:4)",202,"3Ys_Y-YY")])
g("g27_4y", base(["loop(r,1,12){cell(r,3) = 1000 + 300*cos(r/2);}"]) + [plot("(1,2:5)",202,"4Ys_YY-YY")])
g("g28_panel2", base() + ["plotstack iy:=(1,2:3) plot:=200;"])
g("g29_panel4", base() + ["plotxy iy:=(1,2:5) plot:=202 ogl:=[<new template:=PAN4 name:=G>];"])
g("g30_xbreak", base(["loop(r,1,12){if(r>6) cell(r,1) = r+40;}"]) + [plot("(1,2)",202,"linesymb"), "layer.x.from = 0; layer.x.to = 54; layer.x.inc = 2; layer.x.break = 1; layer.x.breaks = 1; layer.x.break1.from = 8; layer.x.break1.to = 44;"])
g("g31_ybreak", base(["loop(r,1,12){if(r>6) cell(r,2) = cell(r,2)+200;}"]) + [plot("(1,2)",203,"column"), "layer.y.from = 0; layer.y.to = 240; layer.y.inc = 10; layer.y.break = 1; layer.y.breaks = 1; layer.y.break1.from = 40; layer.y.break1.to = 200;"])
g("g32_reverse", base() + [plot("(1,2)",202,"linesymb"), "layer.x.from = 13; layer.x.to = 0; layer.y.from = 30; layer.y.to = 0;"])
g("g33_ticks", base() + [plot("(1,2)",200,"line"), "layer.x.from = 0; layer.x.to = 12; layer.x.inc = 3; layer.x.minorTicks = 2; layer.y.from = 5; layer.y.to = 30; layer.y.inc = 7.5; layer.y.minorTicks = 4; layer.x.ticks = 5; layer.y.ticks = 10; layer.x.label.pt = 26; layer.y.label.numFormat = 1; layer.y.label.decPlaces = 2;"])
g("g34_legend", base(['col(B)[C]$="run 1"; col(C)[C]$="run 2"; col(D)[C]$="run 3"; col(E)[C]$="run 4";']) + [plot("(1,2:5)",202,"linesymb"), "legend.x = 4; legend.y = 20; legend.fsize = 18;"])
g("g35_labels", base() + [plot("(1,2)",201,"scatter"),
    r'label -a 3 25 -n T1 "\b(Bold) \i(italic) \u(under) x\+(2) H\-(2)O \g(abD) \c4(red)";',
    r'label -a 3 20 -n T2 "Two lines%(CRLF)second line"; T2.fsize = 28;',
    'label -a 8 12 -n T3 "rotated"; T3.rotate = 30;',
    'xb.text$ = "Elapsed \\i(t) (s)"; yl.text$ = "\\g(D)\\i(V) / \\g(m)V";'])
g("g36_drop", base() + [plot("(1,2)",201,"DROPLINE")])
g("g37_steph", base() + [plot("(1,2)",202,"linesymb"), "set %C -l 11;"])
g("g37b_stepv", base() + [plot("(1,2)",202,"linesymb"), "set %C -l 12;"])
g("g38_spline", base(["loop(r,1,12){cell(r,2) = 10+((r*7) - int(r*7/5)*5)*3;}"]) + [plot("(1,2)",202,"linesymb"), "set %C -l 8;"])
g("g38b_bspline", base(["loop(r,1,12){cell(r,2) = 10+((r*7) - int(r*7/5)*5)*3;}"]) + [plot("(1,2)",202,"linesymb"), "set %C -l 9;"])
g("g39_missing", base(["col(B)[5] = 0/0; col(B)[9] = 0/0; col(C)[3] = 0/0;"]) + [plot("(1,2:3)",202,"linesymb")])
g("g40_masked", base(["range r1=col(B)[4:5]; mark -a r1; range r2=col(C)[8:8]; mark -a r2;"]) + [plot("(1,2:3)",202,"linesymb")])
g("g41_styles", base() + [plot("(1,2:4)",202,"linesymb"), "layer -gu; range p1 = 1; range p2 = 2; range p3 = 3;",
    "set p1 -k 1; set p1 -z 18; set p1 -w 1500; set p1 -c color(red); set p1 -d 1;",
    "set p2 -k 3; set p2 -z 6; set p2 -w 500; set p2 -c color(green); set p2 -d 2;",
    "set p3 -k 5; set p3 -z 12; set p3 -kf 2; set p3 -c color(magenta); set p3 -d 3; legendupdate;"])
g("g42_stack", base() + [plot("(1,2:4)",200,"STACK")])
g("g43_grid", base() + [plot("(1,2)",200,"line"), "layer.x.showgrids = 3; layer.y.showgrids = 1; layer.x.showAxes = 3; layer.y.showAxes = 3; layer.x.showLabels = 3; layer.y.showLabels = 3; xt.text$ = \"Top title\"; xb.fsize = 28;"])
g("g44_colors", base() + [plot("(1,2:4)",201,"scatter"), "layer.color = color(ltgray); page.color = color(white); layer.x.color = color(blue); layer.y.thickness = 4; layer.x.thickness = 4; layer.x.label.color = color(red);"])
for name, lines in G.items():
    lines = list(lines)
    lines.append(f'save {B}\\opj\\{name}.opj;')
    lines.append(f'expGraph type:=png path:="{B}\\origin" filename:={name} overwrite:=1 tr1.unit:=2 tr1.width:=800;')
    lines += ['$page.name$', '?page.nlayers', '?layer.x.from', '?layer.x.to', '?layer.x.inc', '?layer.y.from', '?layer.y.to', '?layer.y.inc', '?page.width', '?page.height', '$legend.text$']
    open(os.path.join(B,"scripts",name+".lines.txt"),"w",encoding="utf-8").write("\n".join(lines)+"\n")
print(len(G))
