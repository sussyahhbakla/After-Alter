import sys; sys.path.insert(0, "/home/user/tmp/deblur/lab/src")
from q3 import *
F = foreign(); T = twelve(); L_ = Lab2()
for data in (T, F):
    print('%-10s' % '', ' '.join('%-12s' % d[0] for d in data))
    for tag, kw in (('Standard', {}), ('High', dict(method=2))): print('%-10s' % tag, ' '.join('%.4f %4.1f ' % (lambda s: (s[2], s[0]))(score(fr[2], np.clip(L_.clip(fr, 2, reach=1, **kw)[..., :3], 0, 1), sh[2])) for n, fr, sh in data), flush=True)
