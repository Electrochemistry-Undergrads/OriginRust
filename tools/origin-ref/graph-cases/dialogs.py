"""The dialogs of Origin's tools: python dialogs.py DIR writes DIR/s; run those through origin-pool.ps1. DIR/o then holds a
control list (.txt) and a picture (.png) of each."""
import os, sys
D=os.path.abspath(sys.argv[1])
for k in 'so': os.makedirs(os.path.join(D,k),exist_ok=True)
XY='newbook; wks.ncols=4; loop(i,1,60){ cell(i,1)=i/5; cell(i,2)=5+10*exp(-(i/5-6)^2/2)+0.2*sin(i*9); cell(i,3)=8-0.5*i/5+0.3*cos(i*7); cell(i,4)=mod(i,3)+1; };'
W1=XY+' worksheet -s 2 0 2 0;'; W2=XY+' worksheet -s 2 0 3 0;'; G=XY+' plotxy iy:=(1,2) plot:=202;'
M='newbook mat:=1; mdim cols:=20 rows:=16 x1:=0 x2:=4 y1:=0 y2:=3; matrix -v sin(x)*cos(y);'
L={}
def add(pre,names):
    for n in names.split(): L[n.replace(':','_')]=(pre,n.split(':')[0]+' -d;')
add(W1,'smooth interp1 interp1xy interp1q differentiate integ1 fft1 ifft1 stft fft_filters fft_filter2 hilbert envelope corr1 conv deconv coherence rnormalize normalize cwt dwt idwt wtsmooth wtdenoise iirfilter subtract_line subtract_ref mathtool simpcurve reducedup reduce_ex reducerows reducexy avecurves vnormalize medianflt1 pkfind blfit blauto subtract')
add(W1,'discfreqs freqcounts colstats rowstats normtest corrcoef ttest1 ttest2 ttestpair rowttest2 vartest1 vartest2 signrank1 signrank2 mwtest kstest2 kwanova friedman mediantest pca kmeans discrim plsr kaplanmeier phm_Cox weibullfit roc chart qc grubbs qtest power1 ttest1sample')
add(W1,'wsort wreplace wtranspose wstackcol wunstackcol wsplit w2m wks2mat wpivot wcellformat wautofill colcopy colswap colmove wrcopy wproperties wcolwidth addsheet wexpand2m wmergexy wkeepdup wcellmask wdeldup xy2xyz filltext patternN patternT patternD ttol transpose')
add(G,'legendupdate layarrange laymanage laycolor layadd laysetunit layswap layalign merge_graph gxy2w g2w fitlr FitLinear FitPolynomial FitMR nlbegin fitpoly palApply plotstack addline newlayer axis_scrollbar expGraph img2g graphpage laylink rescale speedmode g2ppt addtool_curve_integ addtool_curve_risetime addtool_quickfit addtool_curve_stats addtool_curve_fft')
add(M,'mtranspose mflip mrotate90 minterp2 mexpand mshrink msmooth mproperty mdimension msetvalue mconvert mhistogram m2w mfft2 volume marea minverse mreplace mdim mo2s')
add(XY,'impASC impExcel expASC expWks impinfo sort batchprocess themeEdit imp_ncdf docfind findgraph')
for n,(p,c) in L.items():
    open(os.path.join(D,'s',n+'.lines.txt'),'w').write(p+'\n!'+os.path.join(D,'o',n)+'\n'+c+'\n')
print(len(L))
