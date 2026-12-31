import sys, os, hashlib; sys.path.insert(0, "/home/user/tmp/deblur/lab/src")
from wg import *; from v3 import have3
P = '/home/user/w/deblur/crates/bae-effects/src/effects/temporal/deblur.wgsl'
def variant(*reps):
    s = open(P).read()
    for a, b in reps: assert s.count(a) >= 1, a; s = s.replace(a, b)
    f = '/home/user/tmp/deblur/lab/wgsl/var/%s.wgsl' % hashlib.md5(s.encode()).hexdigest()[:10]; open(f, 'w').write(s); return Lab(files=['effects/temporal/flow_sampling.wgsl', f])
def rows(lab, tag, data, **kw):
    r = []
    for n, fr, sh in data: o = np.clip(lab.clip(fr, 2, reach=1, **kw)[..., :3], 0, 1); r.append(score(fr[2], o, sh[2]))
    print('%-22s' % tag, ' '.join('%.4f %.1f/%2.0f' % (x[2], x[0], x[1]) for x in r), flush=True)
def head(data): print('%-22s' % '', ' '.join('%13s' % d[0] for d in data))
