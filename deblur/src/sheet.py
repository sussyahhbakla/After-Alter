import sys, numpy as np
from PIL import Image
D='/home/user/tmp/deblur/dump/'
W,H=384,216
def rd(n): return np.fromfile(D+n+'.raw','<f4').reshape(H,W,4)[...,:3]
def im(a,s=2): return np.asarray(Image.fromarray((np.clip(a,0,1)*255+.5).astype('u1')).resize((W*s,H*s),0))
for w in sys.argv[1:]:
    t=rd(w+'_true'); rows=[]
    smeared=rd(w+'_2')
    rows.append(np.hstack([im(smeared),im(t)]))
    rows.append(np.hstack([im(rd(w+'_got0')),im(rd(w+'_got1'))]))
    rows.append(np.hstack([im(.5+3*(rd(w+'_got0')-t)),im(.5+3*(rd(w+'_best')-t))]))
    Image.fromarray(np.vstack(rows)).save('/home/user/tmp/deblur/lab/out/r_%s.png'%w)
    for n in ['2','best','got0','got1']:
        e=np.sqrt(((rd(w+'_'+n)-t)**2).mean(-1)); 
        print(w,n,'rms %.4f'%np.sqrt((e**2).mean()), 'median %.4f'%np.median(e), 'p90 %.4f p99 %.4f'%tuple(np.quantile(e,[.9,.99])))
