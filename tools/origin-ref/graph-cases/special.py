"""Statistical, matrix, 3D and other special graphs for graph-compare.py: python special.py DIR [NAME ...] writes DIR/scripts."""
import os, sys

ROOT = os.path.abspath(sys.argv[1])
OUT = os.path.join(ROOT, 'origin')
S = os.path.join(ROOT, 'scripts')
os.makedirs(OUT, exist_ok=True)
os.makedirs(S, exist_ok=True)


def book(ncols, nrows, exprs, types=None):
    L = ['newbook name:=D sheet:=1 option:=lsname;', 'wks.ncols=%d; wks.nrows=%d;' % (ncols, nrows)]
    body = ' '.join('cell(i,%d)=%s;' % (k + 1, e) for k, e in enumerate(exprs) if e is not None)
    L.append('loop(i,1,%d){ %s }' % (nrows, body))
    if types:
        for k, t in types.items():
            L.append('wks.col%d.type=%d;' % (k, t))
    return L


XY3 = book(4, 12, ['i', '10+3*i+4*sin(i)', '30-1.5*i+3*cos(i)', '18+i*i/10'])
BOX = book(3, 40, ['10+5*sin(i*1.7)+i/10', '14+7*sin(i*2.3)+3*cos(i*0.9)', '8+4*cos(i*1.1)+((i==5)*20)'])
HIST = book(2, 200, ['50+10*sin(i*12.9898)*cos(i*78.233)+8*sin(i*4.37)', '60+6*sin(i*3.3)+5*cos(i*7.7)'])
SM = book(3, 30, ['i+3*sin(i)', '2*i+8*cos(i*1.3)', '50-i+6*sin(i*2.1)'])
BUB = book(4, 15, ['i', '20+10*sin(i*0.8)', '5+2*i', 'i*i'])
XYZ = book(3, 100, ['mod(i-1,10)+0.3*sin(i)', 'int((i-1)/10)+0.3*cos(i)', 'sin((mod(i-1,10))/3)*cos((int((i-1)/10))/3)*10'], {3: 6})
TRI = book(3, 12, ['0.1+0.05*mod(i,7)', '0.15+0.04*mod(i*3,8)', '1-cell(i,1)-cell(i,2)'], {3: 6})
POL = book(2, 37, ['(i-1)*10', '1+sin((i-1)*10*3.14159265/180*3)^2*2'])
VAM = book(4, 10, ['i', 'i+2*sin(i)', 'i*0.6', '1+i*0.3'])
VXY = book(4, 10, ['i', 'i+2*sin(i)', 'i+0.8', 'i+2*sin(i)+1+cos(i)'], {3: 4, 4: 1})
WR = book(2, 120, ['mod(i*47.3,360)', '1+9*abs(sin(i*0.37))'])
PIE = book(2, 5, ['i', '(i==1)*35+(i==2)*25+(i==3)*20+(i==4)*12+(i==5)*8'])
HLC = book(4, 15, ['i', '22+i/2+2*sin(i)', '16+i/2+cos(i)', '19+i/2+sin(i*2)'])
WF = book(5, 60, ['i/6', 'exp(-(i-20)*(i-20)/40)*10', 'exp(-(i-25)*(i-25)/50)*8', 'exp(-(i-30)*(i-30)/60)*9', 'exp(-(i-35)*(i-35)/70)*7'])
S3 = book(3, 30, ['i/5', 'cos(i/3)*5', 'sin(i/3)*5+i/4'], {3: 6})


def mat(cols=30, rows=20):
    return ['newbook mat:=1 name:=M;', 'mdim cols:=%d rows:=%d x1:=-3 x2:=3 y1:=-2 y2:=2;' % (cols, rows),
            'msetvalue? ;']


MAT = ['newbook mat:=1 name:=M;', 'mdim cols:=30 rows:=20 x1:=-3 x2:=3 y1:=-2 y2:=2;',
       'matrix -v 10*exp(-((x-0.5)^2+y^2))-6*exp(-((x+1.2)^2+(y-0.4)^2)*2);']
MATB = ['newbook mat:=1 name:=M;', 'mdim cols:=12 rows:=8 x1:=1 x2:=12 y1:=1 y2:=8;', 'matrix -v 5+sin(x/2)*cos(y/2)*4;']


def sel(a, b=None):
    return 'worksheet -s %d 0 %d 0;' % (a, b or a)


G = {
    'box': BOX + [sel(1, 3), 'worksheet -p 206 Box;'],
    'hist': HIST + [sel(1), 'worksheet -p 219 Hist;'],
    'histprob': HIST + [sel(1), 'win -t Plot HistProb;'],
    'histprob2': HIST + [sel(1), 'worksheet -p 219 HistProb;'],
    'stackhist': HIST + [sel(1, 2), 'plotstack iy:=[D]1!(1,2) plot:=219;'],
    'mhisto': HIST + [sel(1, 2), 'worksheet -p 219 MHisto;'],
    'scattermat': SM + [sel(1, 3), 'plotmatrix irng:=[D]1!(1,2,3);'],
    'bubble': BUB + [sel(2, 3), 'worksheet -p 193 Bubble;'],
    'cmap': BUB + [sel(2, 3), 'worksheet -p 247 CMAP;'],
    'contour': MAT + ['worksheet -p 226 contour;'],
    'contgray': MAT + ['worksheet -p 226 contgray;'],
    'contline': MAT + ['worksheet -p 226 contline;'],
    'heatmap': MAT + ['worksheet -p 226 heatmap;'],
    'image': MAT + ['worksheet -p 220 image;'],
    'tricontour': XYZ + [sel(3), 'worksheet -p 243 TriContour;'],
    'polar': POL + [sel(1, 2), 'worksheet -P 192 Polar;'],
    'polarcont': XYZ + [sel(3), 'worksheet -p 243 PolarContour;'],
    'ternary': TRI + [sel(1, 3), 'worksheet -P 245 Ternary;'],
    'terncont': TRI + [sel(1, 3), 'worksheet -p 185 TernaryContour;'],
    'smith': book(2, 20, ['0.2+i*0.1', 'sin(i/3)']) + [sel(1, 2), 'worksheet -P 193 SmithCht;'],
    'waterfall': WF + [sel(2, 5), 'worksheet -P 210 water3d;'],
    'waterfall2d': WF + [sel(2, 5), 'win -t Plot WATERFAL;'],
    'vxyam': VAM + [sel(2, 4), 'worksheet -p 208 vector;'],
    'vxyxy': VXY + [sel(2, 4), 'worksheet -p 218 VectXYXY;'],
    'windrose': WR + [sel(1, 2), 'plot_windrose iy:=[D]1!(1,2);'],
    'pie': PIE + [sel(2), 'worksheet -p 225 Pie;'],
    'hlc': HLC + [sel(2, 4), 'worksheet -p 205 HLClose;'],
    'scatter3d': S3 + [sel(3), 'worksheet -P 240 3d;'],
    'gl3dscatter': S3 + [sel(3), 'worksheet -P 240 gl3d;'],
    'bar3d': MATB + ['worksheet -p 242 3Dbars;'],
    'bar3dxyy': XY3 + [sel(2, 4), 'worksheet -P 212 Bar3d;'],
    'ribbon': XY3 + [sel(2, 4), 'worksheet -P 211 Ribbon;'],
    'walls': XY3 + [sel(2, 4), 'worksheet -P 210 Walls;'],
    'surface': MAT + ['worksheet -p 242 cmap;'],
    'mesh': MAT + ['worksheet -p 242 mesh;'],
    'wireframe': MAT + ['worksheet -p 242 wirefrm;'],
    'wireface': MAT + ['worksheet -p 242 wireface;'],
    'xconst': MAT + ['worksheet -p 242 xconst;'],
    'floatcol': XY3 + [sel(2, 3), 'worksheet -p 207 FloatCol;'],
    'floatbar': XY3 + [sel(2, 3), 'worksheet -p 207 FloatBar;'],
    'colstats': BOX + [sel(1, 3), 'worksheet -p 206 ColumnScatter;'],
}

names = sys.argv[2:] or list(G)
for n in names:
    lines = ['doc -s;', 'doc -n;'] + G[n]
    lines += ['win -o %H {?page.name$}', 'string gn$=%H;', '$gn$', '?page.nlayers', '?layer.nplots',
              'expGraph type:=png path:="%s" filename:="%s" overwrite:=replace tr1.unit:=2 tr1.width:=800;' % (OUT, n),
              'save %s;' % os.path.join(ROOT, 'opj', n + '.opj')]
    lines = [l for l in lines if not l.startswith('win -o %H {')]
    open(os.path.join(S, n + '.lines.txt'), 'w').write('\n'.join(lines) + '\n')
print(' '.join(names))
