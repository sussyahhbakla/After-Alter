import sys; sys.path.insert(0, "/home/user/tmp/deblur/lab/src")
from v2 import *; from tune import have, score; import time
data = have()
for tag, kw in (('std 4/8', dict(texel=4, T=8)), ('4/4', dict(texel=4, T=4, narrow=2.)), ('4/4 n1', dict(texel=4, T=4, narrow=1.)), ('hq 2/16', dict(texel=2, T=16)), ('2/8 n2', dict(texel=2, T=8, narrow=2.)), ('2/8 n1', dict(texel=2, T=8, narrow=1.)), ('8/4', dict(texel=8, T=4))):
    r = []; t0 = time.time()
    for n, fr, sh in data:
        o = deblur2(fr, 2, [1, 3], **kw); r.append((n, *score(fr[2], o, sh[2])))
        if n in ('move',): save(O + 'hq_%s_%s.png' % (n, tag.replace(' ', '_').replace('/', '-')), np.concatenate([fr[2], o, sh[2]], 1))
    print('%-8s %4.0f s ' % (tag, time.time() - t0), ' | '.join('%s -%.1f +%.1f %.4f' % x for x in r))
