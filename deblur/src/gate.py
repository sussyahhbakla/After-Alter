import sys; sys.path.insert(0, "/home/user/tmp/deblur/lab/src")
from v2 import *; from tune import have, score
data = have()
for tag, kw in (('std', dict(gate=False)), ('std 5 7', {}), ('std 7 7', dict(r0=7.)), ('std 4 5', dict(r0=4., r1=5.)), ('hq 5 7', dict(texel=2, T=16)), ('hq 7 7', dict(texel=2, T=16, r0=7.)), ('hq 4 5', dict(texel=2, T=16, r0=4., r1=5.)), ('hq 5 5', dict(texel=2, T=16, r0=5., r1=5.))):
    r = []
    for n, fr, sh in data: o = deblur2(fr, 2, [1, 3], **kw); r.append((n, *score(fr[2], o, sh[2])))
    print('%-8s' % tag, ' | '.join('%s -%.1f +%.1f %.4f' % x for x in r))
