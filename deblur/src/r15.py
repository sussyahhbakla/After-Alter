import sys; sys.path.insert(0, "/home/user/tmp/deblur/lab/src")
from r1 import *
from scene import *
def made_of(f, **k):
    keep = wg2.NEW; wg2.NEW = f; l = Lab2(**k); wg2.NEW = keep; return l
def rimband(a, sh, b):
    f = (a - sh) ** 2; g = f[b:-b, b:-b]; return float(np.sqrt((f.sum() - g.sum()) / (f.size - g.size))), float(np.sqrt(g.mean()))
import q3
REPO = '/home/user/w/deblur/crates/bae-effects/src/effects/temporal/deblur.wgsl'
if __name__ == '__main__':
    old = made_of('/home/user/tmp/deblur/lab/wgsl/new/old_rim.wgsl'); new = made_of(REPO); A = [('before', old), ('now', new)]
    F = q3.foreign()
    for i in range(0, len(F), 6): rows(A, F[i:i + 6])
    T = twelve(); print('High Quality')
    names = ('big', 'mid', 'small', 'roll', 'soft', 'huge', 'flick', 'move', 'noisy', '3px', '1.6px', 'tight')
    D = {x[0]: x for x in T}
    for n in names:
        _, fr, sh = D[n]; r = []
        for l in (old, new):
            o = np.clip(l.clip(fr, 2, reach=1, method=2)[..., :3], 0, 1); a, b = rimband(o, sh[2], 40); r.append('%.4f/%.4f' % (a, b))
        a, b = rimband(fr[2], sh[2], 40); print('%-8s smeared rim/inside %.4f/%.4f  before %s  now %s' % (n, a, b, *r))
