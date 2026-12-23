import sys
exec(open('anchors.py').read().split("for name, rows")[0])
def runs(a):
    out=[];s=None;p=None
    for v in a:
        if s is None: s=p=v
        elif v==p+1: p=v
        else: out.append((s,p)); s=p=v
    if s is not None: out.append((s,p))
    return out
for f in sys.argv[1:]:
    for name, rows in sheets(f).items():
        a=[i for i,(x,y,bx,by) in enumerate(rows) if abs(by-y)<=1e-12*max(1,abs(y))]
        print(name, runs(a))
